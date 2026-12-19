// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS: Accessibility backend, AppKit UI, LaunchAgent autostart and the `launchctl`
//! service commands.

use std::io::Write;
use std::path::Path;
use std::sync::{Arc, LazyLock};

use tessera_backend::{BackendRegistry, SessionFacts};
use tessera_backend_macos::{MacOsAxFactory, SystemAxClient};
use tessera_i18n::{FluentArgs, Localizer};
use tessera_ui::autostart::{AutostartError, AutostartProvider};
use tessera_ui::{Platform, UiRegistry};
use tessera_ui_platform_macos::autostart::service::{
    LaunchAgentService, Launchctl, ServiceAction, ServiceError, ServiceStatus, SystemLaunchctl,
};

use super::{NativePlatform, service_io_failure};
use crate::message_ids::SERVICE_COMMAND_ERROR;
use crate::{AppError, ServiceCommand};

fn live_service() -> Result<LaunchAgentService, AppError> {
    let home = super::dirs()?.home.clone();
    let executable =
        std::env::current_exe().map_err(|error| service_error(ServiceError::Io(error)))?;
    Ok(LaunchAgentService::new(
        Path::new(&home),
        &tessera_ui_platform_macos::autostart::backend::running_launch_agent_label(),
        executable,
        rustix::process::getuid().as_raw(),
        SystemLaunchctl,
    ))
}

pub fn run_launchd_service(
    command: ServiceCommand,
    json: bool,
    localizer: &Localizer,
    out: &mut dyn Write,
    service: &LaunchAgentService<impl Launchctl>,
) -> Result<(), AppError> {
    run_service_with(command, json, localizer, out, service, reload)
}

pub fn run_service_with(
    command: ServiceCommand,
    json: bool,
    localizer: &Localizer,
    out: &mut dyn Write,
    service: &LaunchAgentService<impl Launchctl>,
    reload_fn: impl FnOnce() -> Result<(), AppError>,
) -> Result<(), AppError> {
    let action = match command {
        ServiceCommand::Install => ServiceAction::Install,
        ServiceCommand::Uninstall => ServiceAction::Uninstall,
        ServiceCommand::Start => ServiceAction::Start,
        ServiceCommand::Stop => ServiceAction::Stop,
        ServiceCommand::Restart => ServiceAction::Restart,
        ServiceCommand::Enable => ServiceAction::Enable,
        ServiceCommand::Disable => ServiceAction::Disable,
        ServiceCommand::Reload => return reload_fn(),
        ServiceCommand::Status => {
            // launchd's "not found" is the observed `loaded: false`, not a failure.
            let status = service.status().map_err(service_error)?;
            let line = if json {
                serde_json::json!({
                    "unit": service.label(),
                    "installed": status.installed,
                    "loaded": status.loaded,
                    "active": status.active,
                    "pid": status.pid,
                })
                .to_string()
            } else {
                let state = match status {
                    ServiceStatus { active: true, .. } => "running",
                    ServiceStatus { loaded: true, .. } => "loaded",
                    _ => "unloaded",
                };
                let mut args = FluentArgs::new();
                args.set(
                    "plist",
                    if status.installed {
                        "installed"
                    } else {
                        "missing"
                    },
                );
                args.set("state", state);
                // launchd prints a pid with every running job; "?" only if it ever does not.
                args.set(
                    "pid",
                    status
                        .pid
                        .map_or_else(|| "?".to_owned(), |pid| pid.to_string()),
                );
                localizer.text_with(SERVICE_STATUS, &args)
            };
            return writeln!(out, "{line}").map_err(service_io_failure);
        }
    };
    service.run(action).map_err(service_error)?;
    if json {
        let report = serde_json::json!({
            "unit": service.label(),
            "command": action.word(),
            "success": true,
        });
        writeln!(out, "{report}").map_err(service_io_failure)?;
    }
    Ok(())
}

fn reload() -> Result<(), AppError> {
    let path = super::dirs()?
        .instance_lock()
        .map_err(|error| AppError::with_detail(crate::message_ids::LIFECYCLE, error.to_string()))?;
    reload_at(&path, send_sighup)
}

pub fn reload_at(
    path: &Path,
    send: impl FnOnce(u32) -> std::io::Result<()>,
) -> Result<(), AppError> {
    super::single_instance::reload_with(path, send)
}

fn send_sighup(pid: u32) -> std::io::Result<()> {
    let pid = i32::try_from(pid)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
        .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidData))?;
    rustix::process::kill_process(pid, rustix::process::Signal::HUP).map_err(Into::into)
}

// The ids only the LaunchAgent needs; the shared `SERVICE_*` ids live in `message_ids`.
const SERVICE_NOT_INSTALLED: tessera_i18n::Message = tessera_i18n::ids::ERROR_SERVICE_NOT_INSTALLED;

const SERVICE_STATUS: &str = "cli-service-status";

/// The catalog's wording of a service failure; `launchctl`'s own message is the detail.
pub fn service_error(error: ServiceError) -> AppError {
    match error {
        ServiceError::Io(error) => AppError::with_detail(SERVICE_COMMAND_ERROR, error.to_string()),
        ServiceError::Autostart(error) => {
            AppError::with_detail(SERVICE_COMMAND_ERROR, error.to_string())
        }
        ServiceError::Launchctl { detail, .. } if !detail.is_empty() => {
            AppError::with_detail(SERVICE_COMMAND_ERROR, detail)
        }
        ServiceError::Launchctl { code, .. } => match code {
            Some(code) => {
                AppError::with_detail(crate::message_ids::SERVICE_EXIT_STATUS, code.to_string())
            }
            None => AppError::new(crate::message_ids::SERVICE_TERMINATED),
        },
        ServiceError::NotInstalled(path) => {
            AppError::with_detail(SERVICE_NOT_INSTALLED, path.display().to_string())
        }
        ServiceError::Foreign(path) => {
            AppError::with_detail(SERVICE_COMMAND_ERROR, path.display().to_string())
        }
    }
}

/// The macOS session adapters.
pub(super) struct Native;

impl NativePlatform for Native {
    fn compiled_backends() -> BackendRegistry {
        // `SystemAxClient::new` is not `const`, so the factory is built on first use.
        static FACTORY: LazyLock<MacOsAxFactory<SystemAxClient>> = LazyLock::new(|| {
            // Smoke hook: no observer makes the session fall back to the inventory poll.
            let force_poll = std::env::var_os("TESSERA_MACOS_FORCE_POLL").is_some();
            MacOsAxFactory::new(Arc::new(SystemAxClient::new().with_force_poll(force_poll)))
        });
        BackendRegistry::new().register(&*FACTORY)
    }

    fn serve_integrations_for(
        _facts: SessionFacts<'_>,
        _language: &crate::ProcessLanguage,
    ) -> Result<(), AppError> {
        Ok(())
    }

    fn connect_integrations_for(_facts: SessionFacts<'_>) -> Result<(), AppError> {
        Ok(())
    }

    /// macOS has no opt-in integration to install: the preferences show no row.
    fn integration(
        _facts: SessionFacts<'_>,
    ) -> Option<std::sync::Arc<dyn tessera_ui::IntegrationProvider>> {
        None
    }

    fn register_ui(registry: UiRegistry) -> UiRegistry {
        let registry = registry.register(&tessera_ui_macos::AppKitProviderFactory::SYSTEM);
        #[cfg(feature = "ui-iced")]
        let registry = registry.register(&tessera_ui_iced::IcedProvider::SYSTEM);
        // Without `ui-iced`, iced is still named and refused with a typed reason, not absent.
        #[cfg(not(feature = "ui-iced"))]
        static ICED_STAND_IN: tessera_ui::plugin::UnloadedPlugin =
            tessera_ui::plugin::UnloadedPlugin::new(
                tessera_ui::UiProviderId::ICED,
                tessera_ui::UiUnavailableReason::NotCompiled,
            );
        #[cfg(not(feature = "ui-iced"))]
        let registry = registry.register(&ICED_STAND_IN);
        registry
    }

    /// An exclusive lock on a file in the per-user Application Support directory,
    /// held for the process life: AppKit has no `GApplication` bus name.
    fn claim_single_instance() -> Result<bool, AppError> {
        static HELD: std::sync::OnceLock<super::single_instance::InstanceLock> =
            std::sync::OnceLock::new();
        let failure = |error: std::io::Error| {
            AppError::with_detail(crate::message_ids::LIFECYCLE, error.to_string())
        };
        let path = super::dirs()?.instance_lock().map_err(|error| {
            AppError::with_detail(crate::message_ids::LIFECYCLE, error.to_string())
        })?;
        if let Some(directory) = path.parent() {
            std::fs::create_dir_all(directory).map_err(failure)?;
        }
        let file = super::single_instance::lock_file(&path).map_err(failure)?;
        Ok(file.is_some_and(|file| HELD.set(file).is_ok()))
    }

    fn autostart(
        platform: Option<Platform>,
        _locale: &'static str,
    ) -> Option<Result<Box<dyn AutostartProvider>, AppError>> {
        fn live() -> Result<Box<dyn AutostartProvider>, AppError> {
            let home = super::dirs()?.home.clone();
            let executable = std::env::current_exe()
                .map_err(|err| AutostartError::IoFailure(err.to_string()))?;
            Ok(Box::new(
                tessera_ui_platform_macos::autostart::agent::MacOsLaunchAgentAutostartProvider::with_backend(
                    executable,
                    Arc::new(tessera_ui_platform_macos::autostart::backend::NativeAutostartBackend::from_home(
                        home.into_os_string(),
                        &tessera_ui_platform_macos::autostart::backend::running_launch_agent_label(),
                    )),
                    Arc::new(SystemLaunchctl),
                    rustix::process::getuid().as_raw(),
                ),
            ))
        }
        matches!(platform, Some(Platform::MacOs)).then(live)
    }

    /// `tessera service` on macOS: Tessera's own LaunchAgent through `launchctl`. `reload` is
    /// SIGHUP to the pid the instance lock records, the signal the
    /// daemon already reloads on.
    fn service(
        command: ServiceCommand,
        json: bool,
        out: &mut dyn Write,
    ) -> Option<Result<(), AppError>> {
        Some(live_service().and_then(|service| {
            run_launchd_service(
                command,
                json,
                &crate::resolve_locale_from_env().localizer(),
                out,
                &service,
            )
        }))
    }
}

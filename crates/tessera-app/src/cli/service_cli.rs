// SPDX-License-Identifier: GPL-3.0-or-later
//! Explicit, opt-in management of the user unit. Normal startup never calls systemctl.
//!
//! The mechanism (unit, autostart entry, provider) lives in `tessera-ui-platform-freedesktop` and fails
//! with [`ServiceError`]; this file is the command-line glue: it words the errors, locates the
//! files of this process and prints the result.

use std::io::Write;
use std::path::PathBuf;

use crate::AppError;
use crate::message_ids::{SERVICE_COMMAND_ERROR, SERVICE_ENTRY_EXEC};
use tessera_ui::autostart::service::{
    DesktopServiceManager, ServiceStatusReport, ServiceUnitError, ServiceUnitStatus,
};
use tessera_ui_platform_freedesktop::autostart::{
    AutostartPaths, ServiceError, ServiceManager, ServiceVerb, ShippedFiles, Systemctl,
    SystemdUnitState, UNIT, XdgSystemdAutostart, execute, is_autostart_enabled_with, unit_state,
    unit_status, user_unit_path,
};

pub use crate::cli::ServiceCommand;

impl From<ServiceError> for AppError {
    fn from(error: ServiceError) -> Self {
        match error {
            ServiceError::Io(detail) | ServiceError::Detail(detail) => {
                AppError::with_detail(SERVICE_COMMAND_ERROR, detail)
            }
            ServiceError::Path(path) => {
                AppError::with_detail(SERVICE_COMMAND_ERROR, path.display().to_string())
            }
            ServiceError::ExitStatus(code) => match code {
                Some(code) => {
                    AppError::with_detail(crate::message_ids::SERVICE_EXIT_STATUS, code.to_string())
                }
                None => AppError::new(crate::message_ids::SERVICE_TERMINATED),
            },
            ServiceError::EntryExec => AppError::new(SERVICE_ENTRY_EXEC),
            ServiceError::Timeout => AppError::new(crate::message_ids::SERVICE_TIMEOUT),
            ServiceError::UnitState(state) => {
                AppError::with_detail(crate::message_ids::SERVICE_UNIT_STATUS, state)
            }
        }
    }
}

impl From<ServiceUnitError> for AppError {
    fn from(error: ServiceUnitError) -> Self {
        match error {
            ServiceUnitError::Unsupported(detail) => {
                AppError::with_detail(SERVICE_COMMAND_ERROR, detail)
            }
            ServiceUnitError::PermissionDenied(detail)
            | ServiceUnitError::CommandFailed(detail) => {
                AppError::with_detail(SERVICE_COMMAND_ERROR, detail)
            }
            ServiceUnitError::TimedOut(_) => AppError::new(crate::message_ids::SERVICE_TIMEOUT),
        }
    }
}

/// The files this build ships, compiled in as the fallback for a missing data file.
pub fn shipped() -> ShippedFiles {
    ShippedFiles {
        unit: include_str!("../../data/tessera.service").into(),
        autostart_entry_name: crate::AUTOSTART_ENTRY.into(),
        autostart_entry: include_str!(concat!(
            "../../data/",
            application_id!(),
            "-autostart.desktop"
        ))
        .into(),
        menu_entry_name: crate::DESKTOP_ENTRY.into(),
        menu_entry: include_str!(concat!("../../data/", application_id!(), ".desktop")).into(),
    }
}

/// The unit, the executable and the directories of this process.
pub fn live_paths() -> Result<AutostartPaths, AppError> {
    let dirs = crate::platform::dirs()?;
    Ok(AutostartPaths {
        unit: user_unit_path(&dirs.config_home),
        executable: running_executable().map_err(crate::platform::service_io_failure)?,
        data_dir: crate::bundled_data_dir(),
        system_config_dirs: dirs.system_config_dirs.clone(),
    })
}

/// How the autostart provider words a failure: the catalog text of `error` in `locale`.
fn describe_service_error(error: &ServiceError, locale: &'static str) -> String {
    crate::fatal_message_in(&AppError::from(error.clone()), Some(locale))
}

/// The autostart provider over the real `systemctl --user`; its errors speak `locale`, the
/// language in force when it is built.
pub fn live_autostart(locale: &'static str) -> Result<XdgSystemdAutostart, AppError> {
    Ok(XdgSystemdAutostart::new(
        live_paths()?,
        shipped(),
        Systemctl,
        std::sync::Arc::new(move |error| describe_service_error(error, locale)),
    ))
}

/// This executable's path, without the ` (deleted)` that Linux appends.
fn running_executable() -> std::io::Result<PathBuf> {
    std::env::current_exe().map(without_deleted_suffix)
}

/// `/proc/self/exe` reads `<path> (deleted)` once a package upgrade replaced
/// the binary; the path before the marker is where the new binary now is.
fn without_deleted_suffix(executable: PathBuf) -> PathBuf {
    match executable
        .to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"))
    {
        Some(path) => PathBuf::from(path),
        None => executable,
    }
}

/// Message id of the one-line status of the user unit.
const STATUS_LINE: &str = "cli-service-status-systemd";

/// Writes the unit's observed state as one localized line.
///
/// Every state, a stopped or failed unit included, is a successful answer; only
/// a manager that cannot be queried at all is an error.
pub fn status_to(
    manager: &impl ServiceManager,
    localizer: &tessera_i18n::Localizer,
    out: &mut impl Write,
) -> Result<(), AppError> {
    let installed = manager.unit_exists(UNIT)?;
    let enabled = is_autostart_enabled_with(manager)?;
    let active = manager.query(&["is-active", UNIT])?;
    let state = unit_state(active.trim()).ok_or_else(|| {
        AppError::with_detail(crate::message_ids::SERVICE_UNIT_STATUS, active.trim())
    })?;
    writeln!(out, "{}", status_line(localizer, installed, enabled, state))
        .map_err(crate::platform::service_io_failure)
}

fn status_line(
    localizer: &tessera_i18n::Localizer,
    installed: bool,
    enabled: bool,
    state: SystemdUnitState,
) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("unit", if installed { "installed" } else { "missing" });
    args.set("enabled", if enabled { "enabled" } else { "disabled" });
    args.set(
        "state",
        match state {
            SystemdUnitState::Active => "running",
            SystemdUnitState::Failed => "failed",
            SystemdUnitState::Inactive => "stopped",
            SystemdUnitState::Activating => "starting",
            SystemdUnitState::Deactivating => "stopping",
        },
    );
    localizer.text_with(STATUS_LINE, &args)
}

/// Formats a [`ServiceStatusReport`] as a localized status line.
pub fn status_from_report(
    report: &ServiceStatusReport,
    localizer: &tessera_i18n::Localizer,
) -> String {
    let installed = !matches!(report.status, ServiceUnitStatus::NotInstalled);
    let state = match &report.status {
        ServiceUnitStatus::Active => SystemdUnitState::Active,
        ServiceUnitStatus::Failed(_) => SystemdUnitState::Failed,
        ServiceUnitStatus::Inactive | ServiceUnitStatus::NotInstalled => SystemdUnitState::Inactive,
    };
    status_line(localizer, installed, report.autostart_enabled, state)
}

/// Writes the status reported by a [`DesktopServiceManager`] as one localized line.
pub fn status_report_to(
    manager: &dyn DesktopServiceManager,
    localizer: &tessera_i18n::Localizer,
    out: &mut impl Write,
) -> Result<(), AppError> {
    let report = manager.status()?;
    writeln!(out, "{}", status_from_report(&report, localizer))
        .map_err(crate::platform::service_io_failure)
}

/// What `--json` prints: the one place the wire object is built.
enum Wire {
    Status {
        installed: bool,
        enabled: String,
        active: String,
    },
    Done(ServiceVerb),
}

impl Wire {
    fn json(&self) -> serde_json::Value {
        let mut object = serde_json::Map::from_iter([("unit".to_owned(), UNIT.into())]);
        match self {
            Self::Status {
                installed,
                enabled,
                active,
            } => object.extend([
                ("installed".to_owned(), (*installed).into()),
                ("enabled".to_owned(), enabled.as_str().into()),
                ("active".to_owned(), active.as_str().into()),
            ]),
            Self::Done(verb) => object.extend([
                ("command".to_owned(), verb.word().into()),
                ("success".to_owned(), true.into()),
            ]),
        }
        object.into()
    }
}

/// `tessera service <command>`: runs the verb, or prints the observed status.
pub fn run(
    command: ServiceCommand,
    json: bool,
    paths: &AutostartPaths,
    manager: &impl ServiceManager,
    localizer: &tessera_i18n::Localizer,
    mut out: &mut dyn Write,
) -> Result<(), AppError> {
    let verb = match command {
        ServiceCommand::Status if json => {
            let status = unit_status(manager)?;
            let wire = Wire::Status {
                installed: status.installed,
                enabled: status.enabled,
                active: status.active,
            };
            return writeln!(out, "{}", wire.json()).map_err(crate::platform::service_io_failure);
        }
        ServiceCommand::Status => return status_to(manager, localizer, &mut out),
        ServiceCommand::Install => ServiceVerb::Install,
        ServiceCommand::Uninstall => ServiceVerb::Uninstall,
        ServiceCommand::Start => ServiceVerb::Start,
        ServiceCommand::Stop => ServiceVerb::Stop,
        ServiceCommand::Enable => ServiceVerb::Enable,
        ServiceCommand::Disable => ServiceVerb::Disable,
        ServiceCommand::Reload => ServiceVerb::Reload,
        ServiceCommand::Restart => ServiceVerb::Restart,
    };
    execute(verb, paths, &shipped(), manager)?;
    if json {
        writeln!(out, "{}", Wire::Done(verb).json()).map_err(crate::platform::service_io_failure)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{APPLICATION_ID, AUTOSTART_ENTRY, DESKTOP_ENTRY};
    use tessera_ui::autostart::{AUTOSTART_ARG, CONTROLLER_PROGRAM};
    use tessera_ui_platform_freedesktop::DesktopEntry;
    use tessera_ui_platform_freedesktop::autostart::is_managed_autostart_entry;

    #[test]
    fn status_line_has_one_catalog_arg_per_unit_state() {
        use tessera_i18n::Localizer;
        let states = [
            (SystemdUnitState::Active, "running"),
            (SystemdUnitState::Failed, "failed"),
            (SystemdUnitState::Inactive, "stopped"),
            (SystemdUnitState::Activating, "starting"),
            (SystemdUnitState::Deactivating, "stopping"),
        ];
        for locale in tessera_i18n::shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let lines: Vec<String> = states
                .iter()
                .map(|(state, _)| status_line(&localizer, true, true, *state))
                .collect();
            for (index, line) in lines.iter().enumerate() {
                assert!(
                    !line.contains("{ $") && !line.contains("{$"),
                    "{locale}: {line}"
                );
                assert!(
                    lines[..index].iter().all(|other| other != line),
                    "{locale}: two states share the line {line}"
                );
            }
        }
        let english = Localizer::with_locale("en");
        for (state, word) in states {
            assert!(
                status_line(&english, true, true, state).ends_with(word),
                "{word}"
            );
        }
    }

    #[test]
    fn a_binary_replaced_while_running_loses_the_deleted_marker() {
        assert_eq!(
            without_deleted_suffix(PathBuf::from("/usr/bin/tessera (deleted)")),
            PathBuf::from("/usr/bin/tessera")
        );
        assert_eq!(
            without_deleted_suffix(PathBuf::from("/usr/bin/tessera")),
            PathBuf::from("/usr/bin/tessera")
        );
    }

    #[test]
    fn shipped_data_files_carry_the_application_id() {
        let shipped = shipped();
        for template in [&shipped.autostart_entry, &shipped.menu_entry] {
            let entry = DesktopEntry::parse(template).expect("shipped entry parses");
            assert_eq!(entry.get("Icon"), Some(APPLICATION_ID));
        }
        let menu = DesktopEntry::parse(&shipped.menu_entry).unwrap();
        assert_eq!(menu.get("StartupWMClass"), Some(APPLICATION_ID));
        assert_eq!(DESKTOP_ENTRY, format!("{APPLICATION_ID}.desktop"));
        assert_eq!(
            AUTOSTART_ENTRY,
            format!("{APPLICATION_ID}-autostart.desktop")
        );
    }

    /// The static entries and the code that migrates them must name the same
    /// program: a rename that touches only one side would orphan installed entries.
    #[test]
    fn shipped_entries_launch_the_controller_program() {
        let shipped = shipped();
        let autostart = DesktopEntry::parse(&shipped.autostart_entry).unwrap();
        assert_eq!(
            autostart.exec().unwrap(),
            format!("{CONTROLLER_PROGRAM} {AUTOSTART_ARG}")
        );
        assert!(is_managed_autostart_entry(&shipped.autostart_entry));
        let menu = DesktopEntry::parse(&shipped.menu_entry).unwrap();
        assert_eq!(
            menu.exec().unwrap(),
            format!("{CONTROLLER_PROGRAM} --preferences")
        );
    }

    #[test]
    fn unit_template_matches_controller_program_and_argument() {
        let expected = format!("ExecStart=/usr/bin/{CONTROLLER_PROGRAM} {AUTOSTART_ARG}");
        assert!(
            shipped().unit.contains(&expected),
            "tessera.service must launch `{expected}` so render_unit replaces it cleanly"
        );
    }

    /// A provider built while Portuguese is configured words its failures in Portuguese,
    /// whatever the environment says.
    #[test]
    fn an_autostart_failure_is_worded_in_the_language_it_is_built_for() {
        let error = ServiceError::Timeout;
        let portuguese = describe_service_error(&error, "pt-BR");

        assert_eq!(
            portuguese,
            AppError::new(crate::message_ids::SERVICE_TIMEOUT)
                .render(&tessera_i18n::Localizer::with_locale("pt-BR"))
        );
        assert_ne!(portuguese, describe_service_error(&error, "en"));
    }
}

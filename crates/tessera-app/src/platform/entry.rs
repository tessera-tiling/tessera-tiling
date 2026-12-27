// SPDX-License-Identifier: GPL-3.0-or-later
//! The entry points the application calls into the native platform module: backend
//! selection, integrations, the single-instance claim, host facts and the service,
//! GNOME-extension and MCP commands.

use tessera_backend::BackendRegistry;

use super::native::Native;
use super::{NativePlatform, SessionEnvironment, SessionFacts, relaunched};
use crate::{AppError, message_ids};

/// The window-manager backend registry of the running session.
pub fn backend_registry() -> Result<BackendRegistry, AppError> {
    backend_registry_for(SessionEnvironment::from_process().backend_facts())
}

/// The backend registry the given session facts call for.
///
/// The registry holds the compiled-in backend factories; each one declares the
/// session it serves. A session no registered factory serves is unsupported,
/// with the detected desktop and session in the detail.
pub fn backend_registry_for(facts: SessionFacts<'_>) -> Result<BackendRegistry, AppError> {
    let registry = Native::compiled_backends()
        .for_session(&facts)
        .with_own_pid(std::process::id());
    if registry.ids().is_empty() {
        Err(AppError::with_detail(
            message_ids::PLATFORM_UNSUPPORTED_BACKEND,
            facts.unsupported_detail(),
        ))
    } else {
        Ok(registry)
    }
}

/// Serves the integration endpoints of the running session. `language` words what they
/// report once the configuration is read.
pub fn serve_integrations(language: &crate::ProcessLanguage) -> Result<(), AppError> {
    serve_integrations_for(SessionEnvironment::from_process().backend_facts(), language)
}

/// Serves the integration endpoints the given session facts call for.
pub fn serve_integrations_for(
    facts: SessionFacts<'_>,
    language: &crate::ProcessLanguage,
) -> Result<(), AppError> {
    Native::serve_integrations_for(facts, language)
}

/// Tells the peers of the served endpoints that this controller quits.
pub fn leave_integrations() {
    Native::leave_integrations();
}

/// Dials the integration peers of the session `facts` describe that already exist, serving
/// nothing: what a read-only command needs to see the window system the way the controller does.
pub fn connect_integrations_for(facts: SessionFacts<'_>) -> Result<(), AppError> {
    Native::connect_integrations_for(facts)
}

/// The opt-in integration the preferences window offers in the session `facts` describe (the
/// GNOME Shell extension on GNOME Wayland); `None` where the platform has none.
pub fn integration_for(
    facts: SessionFacts<'_>,
) -> Option<std::sync::Arc<dyn tessera_ui::IntegrationProvider>> {
    Native::integration(facts)
}

/// Linux toolkit brokers forward activation before the process claims the listener.
pub(crate) const fn toolkit_claims_first() -> bool {
    cfg!(target_os = "linux")
}

/// `Ok(true)` starts a controller. `Ok(false)` exits after handling a duplicate.
pub fn claim_single_instance(open_preferences: bool) -> Result<bool, AppError> {
    const RELAUNCH_ATTEMPTS: u32 = 20;
    const RELAUNCH_RETRY_PAUSE: std::time::Duration = std::time::Duration::from_millis(100);
    // A relaunch retries for two seconds because its predecessor is still exiting and holds the claim.
    // Linux can release its toolkit broker before its process claim. Windows Restart Manager supplies --autostart without a relaunch marker.
    let relaunch = relaunched();
    let attempts = if relaunch || cfg!(target_os = "linux") || (cfg!(windows) && !open_preferences)
    {
        RELAUNCH_ATTEMPTS
    } else {
        1
    };
    claim_or_forward(
        attempts,
        Native::claim_single_instance,
        || std::thread::sleep(RELAUNCH_RETRY_PAUSE),
        |last| {
            if last || (cfg!(target_os = "linux") && open_preferences && !relaunch) {
                forward_to_running_instance(open_preferences)
            } else {
                Ok(false)
            }
        },
    )
}

/// The claim loop of [`claim_single_instance`], with its effects injected.
fn claim_or_forward(
    attempts: u32,
    mut claim: impl FnMut() -> Result<bool, AppError>,
    mut wait: impl FnMut(),
    mut forward: impl FnMut(bool) -> Result<bool, AppError>,
) -> Result<bool, AppError> {
    for attempt in 1..=attempts {
        if claim()? {
            return Ok(true);
        }
        if forward(attempt == attempts)? {
            return Ok(false);
        }
        if attempt < attempts {
            wait();
        }
    }
    Err(AppError::new(message_ids::ALREADY_RUNNING))
}

/// Tells the running instance to open Preferences; `true` when this platform
/// can reach it (macOS), so the duplicate exits cleanly.
#[cfg(target_os = "macos")]
fn forward_to_running_instance(open_preferences: bool) -> Result<bool, AppError> {
    if open_preferences {
        tessera_ui_platform_macos::reopen::signal_running_instance();
    }
    Ok(true)
}

#[cfg(target_os = "linux")]
fn forward_to_running_instance(open_preferences: bool) -> Result<bool, AppError> {
    if !open_preferences {
        return Ok(true);
    }
    match super::request_open_preferences() {
        Ok(reply) if reply.ok => Ok(true),
        Ok(reply) => Err(reply.into_error("open_preferences")),
        Err(error) if error.message_id() == message_ids::NOT_RUNNING => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(windows)]
fn forward_to_running_instance(open_preferences: bool) -> Result<bool, AppError> {
    Ok(!open_preferences || super::request_open_preferences().is_ok_and(|reply| reply.ok))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn forward_to_running_instance(_open_preferences: bool) -> Result<bool, AppError> {
    Ok(false)
}

/// One fact about the host the diagnostics print (`--debug-info`, the copied report).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFact {
    /// The stable label.
    pub key: &'static str,
    pub value: String,
    /// Whether the report pasted into a public tracker may carry it: a path is not.
    pub paste_safe: bool,
}

/// The facts of the macOS host: system version, architecture, Accessibility grant, bundle
/// and signature kind. Other platforms report their facts through the session variables.
#[cfg(target_os = "macos")]
pub fn host_facts() -> Vec<HostFact> {
    let registry = Native::compiled_backends()
        .for_session(&SessionEnvironment::from_process().backend_facts());
    let (version, build) = match super::native_session_facts() {
        Some(tessera_backend::NativeSessionFacts::MacosAqua {
            major,
            minor,
            patch,
            build,
        }) => (format!("{major}.{minor}.{patch}"), build),
        _ => (String::new(), None),
    };
    host_fact_list(
        &tessera_ui_macos::host_facts(version, build),
        registry.permission_status(),
    )
}

#[cfg(not(target_os = "macos"))]
pub fn host_facts() -> Vec<HostFact> {
    Vec::new()
}

#[cfg(target_os = "macos")]
fn host_fact_list(
    facts: &tessera_ui_macos::HostFacts,
    permission: tessera_backend::PermissionStatus,
) -> Vec<HostFact> {
    let fact = |key, value: String, paste_safe| HostFact {
        key,
        value,
        paste_safe,
    };
    let signing = facts.signing.as_str();
    let mut list = vec![fact("macos", facts.os_version.clone(), true)];
    list.extend(
        facts
            .os_build
            .iter()
            .map(|build| fact("macos-build", build.clone(), true)),
    );
    list.extend([
        fact("arch", facts.arch.to_owned(), true),
        fact("rosetta", facts.translated.to_string(), true),
        fact(
            "stage-manager",
            if facts.stage_manager { "on" } else { "off" }.to_owned(),
            true,
        ),
        fact(
            "accessibility",
            match permission {
                tessera_backend::PermissionStatus::Granted => "trusted",
                tessera_backend::PermissionStatus::Missing => "untrusted",
                tessera_backend::PermissionStatus::NotRequired => "not-required",
            }
            .to_owned(),
            true,
        ),
        fact("signing", signing.to_owned(), true),
        fact(
            "bundle",
            facts.bundle_path.as_ref().map_or_else(
                || format!("- ({signing})"),
                |path| format!("{} ({signing})", path.display()),
            ),
            false,
        ),
    ]);
    list
}

/// Runs the platform service command; unsupported platforms report [`message_ids::PLATFORM_UNSUPPORTED`].
pub fn run_service(
    command: crate::ServiceCommand,
    json: bool,
    out: &mut dyn std::io::Write,
) -> Result<(), AppError> {
    Native::service(command, json, out)
        .unwrap_or_else(|| Err(AppError::new(message_ids::PLATFORM_UNSUPPORTED)))
}

/// Runs `tessera gnome-extension`; only Linux has GNOME Shell, elsewhere it reports
/// [`message_ids::PLATFORM_UNSUPPORTED`].
pub fn run_gnome_extension(
    action: crate::GnomeExtensionAction,
    out: &mut dyn std::io::Write,
) -> Result<(), AppError> {
    #[cfg(target_os = "linux")]
    {
        let dirs = super::dirs().map_err(|error| {
            AppError::with_detail(message_ids::GNOME_EXTENSION_FAILED, error.to_string())
        })?;
        let extension = super::native::gnome_extension(dirs.data_home.clone(), dirs.home.clone());
        crate::cli::gnome_extension::run_live(action, &*extension, out)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (action, out);
        Err(AppError::new(message_ids::PLATFORM_UNSUPPORTED))
    }
}

/// Runs `tessera kwin-script`; only Linux has KWin, elsewhere it reports
/// [`message_ids::PLATFORM_UNSUPPORTED`].
pub fn run_kwin_script(
    action: crate::KwinScriptAction,
    out: &mut dyn std::io::Write,
) -> Result<(), AppError> {
    #[cfg(target_os = "linux")]
    {
        let dirs = super::dirs().map_err(|error| {
            AppError::with_detail(message_ids::KWIN_SCRIPT_FAILED, error.to_string())
        })?;
        let script = super::native::kwin_script(dirs.data_home.clone());
        crate::cli::kwin_script::run_live(action, &*script, out)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (action, out);
        Err(AppError::new(message_ids::PLATFORM_UNSUPPORTED))
    }
}

/// The UI plugin libraries this thread loaded while the registry was built, as
/// (library path, provider names).
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
pub(crate) fn loaded_ui_plugins() -> Vec<(std::path::PathBuf, Vec<String>)> {
    super::ui_plugin::loaded()
        .into_iter()
        .map(|plugin| {
            (
                plugin.path,
                plugin.providers.iter().map(ToString::to_string).collect(),
            )
        })
        .collect()
}

/// Without plugin support, nothing is ever loaded.
#[cfg(not(all(target_os = "linux", feature = "ui-plugins")))]
pub(crate) fn loaded_ui_plugins() -> Vec<(std::path::PathBuf, Vec<String>)> {
    Vec::new()
}

/// Technical failure of an I/O call in a service command, shown with the OS message as its detail.
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn service_io_failure(error: std::io::Error) -> AppError {
    // io::Error has no Tessera variant to map; its text is the technical detail.
    AppError::with_detail(message_ids::SERVICE_COMMAND_ERROR, error.to_string())
}

#[cfg(test)]
mod tests {
    use super::super::test_env as env;
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn the_host_facts_name_system_architecture_grant_signature_and_bundle() {
        let facts = tessera_ui_macos::HostFacts {
            os_version: "15.1.0".to_owned(),
            os_build: Some("24B83".to_owned()),
            arch: "arm64",
            translated: false,
            stage_manager: true,
            accessibility_trusted: false,
            bundle_path: Some("/Applications/Tessera.app".into()),
            signing: tessera_ui_macos::Signing::AdHoc,
        };

        let listed: Vec<_> = host_fact_list(&facts, tessera_backend::PermissionStatus::Missing)
            .into_iter()
            .map(|fact| (fact.key, fact.value, fact.paste_safe))
            .collect();

        assert_eq!(
            listed,
            [
                ("macos", "15.1.0".to_owned(), true),
                ("macos-build", "24B83".to_owned(), true),
                ("arch", "arm64".to_owned(), true),
                ("rosetta", "false".to_owned(), true),
                ("stage-manager", "on".to_owned(), true),
                ("accessibility", "untrusted".to_owned(), true),
                ("signing", "adhoc".to_owned(), true),
                (
                    "bundle",
                    "/Applications/Tessera.app (adhoc)".to_owned(),
                    false
                ),
            ]
        );
    }

    /// Runs only under the Wayland profile of the live-session harness: a real
    /// compositor socket, no X display, no desktop name (so not Plasma). The
    /// KWin backend serves only Plasma; any other Wayland session must be
    /// refused, not served by an X11 backend that cannot reach it.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs wayland: run via the wayland live session"]
    fn a_wayland_session_without_x_is_never_served_by_an_x11_backend() {
        // Only the bare weston profile has no X display and no desktop name. The GNOME and
        // KWin live sessions also have a Wayland socket, but carry Xwayland's DISPLAY and a
        // desktop a backend serves, so this premise does not hold there.
        if !tessera_ui_test_support::test_support::test_env::require_profile(
            "a_wayland_session_without_x",
            &["wayland"],
        ) {
            return;
        }
        assert!(std::env::var_os("DISPLAY").is_none());
        assert_eq!(
            SessionEnvironment::from_process()
                .backend_facts()
                .session_type,
            Some("wayland")
        );
        assert!(backend_registry().is_err());
    }

    /// Xwayland: a Wayland socket next to `DISPLAY`. With `XDG_SESSION_TYPE` unset,
    /// the Wayland socket decides the session type, not the X display.
    #[test]
    fn an_xwayland_session_is_classified_as_wayland() {
        let session =
            SessionEnvironment::read(env(&[("WAYLAND_DISPLAY", "wayland-0"), ("DISPLAY", ":1")]));
        assert_eq!(session.backend_facts().session_type, Some("wayland"));
    }

    fn held() -> Result<bool, AppError> {
        Ok(false)
    }

    #[test]
    fn a_held_claim_forwards_and_exits_cleanly() {
        let mut waits = 0;
        let claimed = claim_or_forward(3, held, || waits += 1, Ok);
        assert!(matches!(claimed, Ok(false)));
        assert_eq!(waits, 2, "waits between attempts, not after the last");
    }

    #[test]
    fn a_held_claim_without_a_way_to_forward_is_already_running() {
        let error =
            claim_or_forward(1, held, || {}, |_| Ok(false)).expect_err("nothing can be told");
        assert_eq!(error.message_id(), message_ids::ALREADY_RUNNING);
    }

    #[test]
    fn a_free_claim_never_forwards() {
        let claimed = claim_or_forward(1, || Ok(true), || {}, |_| panic!("forwarded"));
        assert!(matches!(claimed, Ok(true)));
    }

    #[test]
    fn an_unreachable_owner_that_releases_the_claim_allows_startup() {
        let locked = std::cell::Cell::new(true);
        let result = claim_or_forward(2, || Ok(!locked.get()), || locked.set(false), |_| Ok(false));
        assert!(matches!(result, Ok(true)));
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    #[test]
    fn native_backend_selection_reports_unsupported() {
        let error = backend_registry_for(
            SessionFacts::default()
                .with_desktop(Some("XFCE"))
                .with_session_type(Some("x11"))
                .with_display(Some(":0")),
        )
        .expect_err("native targets have no X11 backend");
        assert_eq!(
            error.message_id(),
            message_ids::PLATFORM_UNSUPPORTED_BACKEND
        );
    }

    /// A bare macOS session (no desktop, no display) is served by the Accessibility
    /// backend, so the "unsupported" outcome above holds only for non-macOS natives.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_bare_macos_session_selects_the_accessibility_backend() {
        let registry = backend_registry_for(SessionFacts::default())
            .expect("the macOS backend serves a session without desktop facts");
        assert_eq!(registry.ids().len(), 1);
    }
}

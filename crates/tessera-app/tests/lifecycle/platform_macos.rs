// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
use std::path::Path;
use tessera_app::message_ids::{
    SERVICE_COMMAND_ERROR, SERVICE_EXIT_STATUS, SERVICE_NOT_RUNNING, SERVICE_TERMINATED,
};
use tessera_app::platform::{reload_at, run_launchd_service, run_service_with, service_error};
use tessera_app::{AppError, ServiceCommand};
use tessera_i18n::Localizer;
use tessera_ui_platform_macos::autostart::service::{
    LaunchAgentService, Launchctl, LaunchctlOutput, ServiceError,
};

const SERVICE_NOT_INSTALLED: tessera_i18n::Message = tessera_i18n::ids::ERROR_SERVICE_NOT_INSTALLED;

/// A launchd that answers every `print` with `output`.
struct Prints(LaunchctlOutput);

impl Launchctl for Prints {
    fn run(&self, args: &[String]) -> std::io::Result<LaunchctlOutput> {
        assert_eq!(args[0], "print", "status must only read");
        Ok(self.0.clone())
    }
}

/// The agent loaded and running as pid 7, below an endpoint block that also says `state`.
fn running() -> Prints {
    Prints(LaunchctlOutput {
        code: Some(0),
        stdout: "gui/501/app.tesseratiling.Tessera = {\n\tstate = running\n\tpid = 7\n\tendpoints = {\n\t\tstate = active\n\t}\n}\n"
            .to_owned(),
        ..Default::default()
    })
}

/// `launchctl print` of a label launchd does not have loaded, as observed live (macOS 27.3).
fn unloaded() -> Prints {
    Prints(LaunchctlOutput {
        code: Some(113),
        stdout: String::new(),
        stderr: "Bad request.\nCould not find service \"app.tesseratiling.Tessera\" in domain for user gui: 501".to_owned(),
    })
}

fn service<L: Launchctl>(home: &Path, launchctl: L) -> LaunchAgentService<L> {
    LaunchAgentService::new(
        home,
        tessera_ui_platform_macos::autostart::agent::MACOS_LAUNCH_AGENT_LABEL,
        "/Applications/Tessera.app/Contents/MacOS/tessera",
        501,
        launchctl,
    )
}

fn english() -> Localizer {
    Localizer::with_locale("en")
}

fn plain_status(service: &LaunchAgentService<impl Launchctl>) -> Result<String, AppError> {
    let mut out = Vec::new();
    run_launchd_service(ServiceCommand::Status, false, &english(), &mut out, service)?;
    Ok(String::from_utf8(out).unwrap())
}

#[test]
fn status_of_an_unloaded_agent_is_a_translated_line_and_not_an_error() {
    let home = tempfile::tempdir().unwrap();
    let text = plain_status(&service(home.path(), unloaded())).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.contains("not installed"), "{text}");
    assert!(text.contains("not loaded"), "{text}");
    assert!(
        !text.contains("Bad request") && !text.contains("Could not find"),
        "launchctl's own text leaked: {text}"
    );
}

#[test]
fn status_of_a_running_agent_is_one_line_with_its_pid_and_no_print_dump() {
    let home = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    run_launchd_service(
        ServiceCommand::Install,
        false,
        &english(),
        &mut out,
        &service(home.path(), running()),
    )
    .unwrap();
    let text = plain_status(&service(home.path(), running())).unwrap();
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.contains("running") && text.contains('7'), "{text}");
    assert!(!text.contains("not installed"), "{text}");
    assert!(
        !text.contains("state =") && !text.contains("endpoints"),
        "{text}"
    );
}

#[test]
fn status_reports_an_unexpected_launchctl_failure_with_its_text_as_detail() {
    let home = tempfile::tempdir().unwrap();
    let failing = Prints(LaunchctlOutput {
        code: Some(5),
        stdout: String::new(),
        stderr: "Operation not permitted".to_owned(),
    });
    let error = plain_status(&service(home.path(), failing)).unwrap_err();
    assert_eq!(
        (error.message_id(), error.detail()),
        (SERVICE_COMMAND_ERROR, Some("Operation not permitted"))
    );
}

#[test]
fn status_json_reports_the_observed_state_of_the_agent() {
    let home = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    run_launchd_service(
        ServiceCommand::Status,
        true,
        &english(),
        &mut out,
        &service(home.path(), running()),
    )
    .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(
        report,
        serde_json::json!({
            "unit": "app.tesseratiling.Tessera",
            "installed": false,
            "loaded": true,
            "active": true,
            "pid": 7,
        })
    );
}

#[test]
fn install_json_names_the_command_and_a_missing_plist_is_a_localized_error() {
    let home = tempfile::tempdir().unwrap();
    let mut out = Vec::new();
    run_launchd_service(
        ServiceCommand::Install,
        true,
        &english(),
        &mut out,
        &service(home.path(), running()),
    )
    .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(report["command"], "install");
    assert_eq!(report["success"], true);

    let empty = tempfile::tempdir().unwrap();
    let error = run_launchd_service(
        ServiceCommand::Start,
        false,
        &english(),
        &mut Vec::new(),
        &service(empty.path(), running()),
    )
    .unwrap_err();
    assert_eq!(error.message_id(), SERVICE_NOT_INSTALLED);
}

#[test]
fn service_failures_map_to_the_catalog_ids_with_launchctls_own_text_as_detail() {
    let refused = |code, detail: &str| ServiceError::Launchctl {
        code,
        detail: detail.to_owned(),
    };
    let mapped = service_error(refused(Some(5), "Bootstrap failed: 5: Input/output error"));
    assert_eq!(mapped.message_id(), SERVICE_COMMAND_ERROR);
    assert_eq!(
        mapped.detail(),
        Some("Bootstrap failed: 5: Input/output error")
    );
    let mapped = service_error(refused(Some(3), ""));
    assert_eq!(
        (mapped.message_id(), mapped.detail()),
        (SERVICE_EXIT_STATUS, Some("3"))
    );
    assert_eq!(
        service_error(refused(None, "")).message_id(),
        SERVICE_TERMINATED
    );
    assert_eq!(
        service_error(ServiceError::Foreign("/x.plist".into())).message_id(),
        SERVICE_COMMAND_ERROR
    );
}

/// Holds the instance lock the way the running controller does: the advisory file lock plus the
/// pid file beside it that `service reload` reads.
fn hold_instance(lock_path: &Path) -> std::fs::File {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path)
        .unwrap();
    file.try_lock().expect("lock held");
    std::fs::write(
        lock_path.with_extension("pid"),
        std::process::id().to_string(),
    )
    .unwrap();
    file
}

#[test]
fn reload_command_signals_the_running_instance_once() {
    let home = tempfile::tempdir().unwrap();
    let lock_path = home.path().join("instance.lock");
    let held = hold_instance(&lock_path);
    let mut sent = Vec::new();
    let mut out = Vec::new();
    run_service_with(
        ServiceCommand::Reload,
        false,
        &english(),
        &mut out,
        &service(home.path(), unloaded()),
        || {
            reload_at(&lock_path, |pid| {
                sent.push(pid);
                Ok(())
            })
        },
    )
    .unwrap();
    assert_eq!(sent, vec![std::process::id()]);
    drop(held);
}

#[test]
fn reload_command_without_an_instance_returns_not_running_and_sends_nothing() {
    let home = tempfile::tempdir().unwrap();
    let lock_path = home.path().join("instance.lock");
    let mut out = Vec::new();
    let error = run_service_with(
        ServiceCommand::Reload,
        false,
        &english(),
        &mut out,
        &service(home.path(), unloaded()),
        || reload_at(&lock_path, |_| panic!("no instance to signal")),
    )
    .unwrap_err();
    assert_eq!(error.message_id(), SERVICE_NOT_RUNNING);
}

#[test]
fn first_question_at_login_never_interrupts_permissions_after_a_late_grant() {
    use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
    use tessera_backend_macos::{MacOsAxFactory, mock::MockAxClient};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let client = std::sync::Arc::new(MockAxClient::observable());
    client.set_trusted(false);
    let factory = Box::leak(Box::new(MacOsAxFactory::new(client.clone())));
    let registry = tessera_backend::BackendRegistry::new().register(factory);
    let mut env = StartupEnv::hermetic();
    env.detect_first_start(&path, None);
    let (mut session, _) =
        App::load_with_registry_and_env(path, "en", &registry, Box::new(SystemClock), env).unwrap();
    session.wait_for_welcome_at_login();
    assert!(session.welcome().unwrap().needs_permission);
    assert_eq!(session.take_welcome_action(), None);
    let _ = session.take_preferences_changes();
    client.set_trusted(true);
    let handled = session.handle(Input::Tick);
    handled.result.unwrap();
    assert!(
        !handled
            .feedback
            .iter()
            .any(|n| n.text.to_lowercase().contains("resumed"))
    );
    let welcome = session.welcome().unwrap();
    assert!(welcome.can_arrange && !welcome.needs_permission);
    // An open first window reads the session again, so its main button changes by itself.
    assert_ne!(
        tessera_ui::preferences_refresh(session.take_preferences_changes()),
        tessera_ui::PreferencesRefresh::None
    );
    assert_eq!(session.take_welcome_action(), None);
    assert!(!session.state().policy.tiling_enabled);
}

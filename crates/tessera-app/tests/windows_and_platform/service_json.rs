// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::Path;
use tessera_app::cli::service_cli::{ServiceCommand, run, shipped};
use tessera_app::message_ids::SERVICE_COMMAND_ERROR;
use tessera_i18n::Localizer;
use tessera_ui_linux_test_support::freedesktop::FakeServiceManager;
use tessera_ui_platform_freedesktop::autostart::{ServiceVerb, UNIT, execute};

#[allow(unused_imports)]
use crate::service_manager_fake;
use service_manager_fake::paths;

/// systemd answers like a unit that is installed, enabled and active.
fn mock() -> FakeServiceManager {
    FakeServiceManager::new()
        .answering("show", "/usr/lib/systemd/user/tessera.service")
        .answering("is-enabled", "enabled")
        .answering("is-active", "active")
        .strict()
}

#[test]
fn failed_service_command_renders_localized_message_and_keeps_json_shape() {
    let manager = FakeServiceManager::new().failing_every_run("systemctl failed");

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join(UNIT);
    let executable = Path::new("/usr/bin/tessera");
    let error = run(
        ServiceCommand::Start,
        true,
        &paths(&path, executable),
        &manager,
        &Localizer::with_locale("en"),
        &mut Vec::new(),
    )
    .unwrap_err();

    assert_eq!(error.message_id(), SERVICE_COMMAND_ERROR);
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let expected = localizer.text(SERVICE_COMMAND_ERROR);
        assert_eq!(
            error.render(&localizer),
            format!("{expected}: systemctl failed")
        );
    }
}

#[test]
fn unwritable_unit_path_renders_localized_io_failure() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("blocker"), "").unwrap();
    // The parent is a regular file, so the unit directory cannot be created.
    let path = temp.path().join("blocker").join("systemd").join(UNIT);
    let manager = FakeServiceManager::new();
    let error = run(
        ServiceCommand::Install,
        true,
        &paths(&path, Path::new("/usr/bin/tessera")),
        &manager,
        &Localizer::with_locale("en"),
        &mut Vec::new(),
    )
    .unwrap_err();

    assert_eq!(error.message_id(), SERVICE_COMMAND_ERROR);
    assert!(
        manager.executed.borrow().is_empty(),
        "a failed write must not reach the service manager"
    );
    for locale in ["pt-BR", "en"] {
        let localizer = Localizer::with_locale(locale);
        let expected = format!("{}: ", localizer.text(SERVICE_COMMAND_ERROR));
        assert!(
            error.render(&localizer).starts_with(&expected),
            "expected {locale} prefix {expected:?}"
        );
    }
}

#[test]
fn status_and_mutations_emit_json_with_mock_manager() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join(UNIT);
    let executable = Path::new("/usr/bin/tessera");
    for (command, name) in [
        (ServiceCommand::Status, "status"),
        (ServiceCommand::Start, "start"),
        (ServiceCommand::Stop, "stop"),
        (ServiceCommand::Enable, "enable"),
        (ServiceCommand::Disable, "disable"),
        (ServiceCommand::Install, "install"),
        (ServiceCommand::Uninstall, "uninstall"),
        (ServiceCommand::Reload, "reload"),
        (ServiceCommand::Restart, "restart"),
    ] {
        let mut output = Vec::new();
        run(
            command,
            true,
            &paths(&path, executable),
            &mock(),
            &Localizer::with_locale("en"),
            &mut output,
        )
        .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(value["unit"], UNIT);
        if command == ServiceCommand::Status {
            assert_eq!(
                value,
                serde_json::json!({"unit": UNIT, "installed": true, "enabled": "enabled", "active": "active"})
            );
        } else {
            assert_eq!(
                value,
                serde_json::json!({"unit": UNIT, "command": name, "success": true})
            );
        }
    }
}

/// The service unit declares `ExecReload=/bin/kill -HUP $MAINPID`, so a
/// reload must reach the running controller as a `systemctl --user reload`.
#[test]
fn reload_and_restart_reach_the_service_manager_as_their_own_commands() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join(UNIT);
    let executable = Path::new("/usr/bin/tessera");
    let manager = FakeServiceManager::new();

    execute(
        ServiceVerb::Reload,
        &paths(&path, executable),
        &shipped(),
        &manager,
    )
    .unwrap();
    execute(
        ServiceVerb::Restart,
        &paths(&path, executable),
        &shipped(),
        &manager,
    )
    .unwrap();

    assert_eq!(
        *manager.executed.borrow(),
        vec![
            vec!["reload".to_string(), UNIT.to_string()],
            vec!["restart".to_string(), UNIT.to_string()],
        ]
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The GNOME Shell extension as the preferences window's integration: the state it reports
//! (absent, installed, outdated, unreadable, connected), and the install and removal it runs
//! once the flow handed over a confirmation, with the same files and shell steps as
//! `tessera gnome-extension`.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use shell_control::RecordingShell;
use tessera_app::platform::gnome::GnomeIntegration;
use tessera_backend_gnome::extension::{extension_dir, installed_script};
use tessera_backend_gnome::integrity::{SHIPPED_EXTENSION_JS, SHIPPED_METADATA};
use tessera_ui::{
    Confirmed, IntegrationAction, IntegrationFault, IntegrationFlow, IntegrationOutcome,
    IntegrationProvider, IntegrationState,
};

use crate::shell_control::{self, install_files};

fn integration(
    home: &Path,
    shell: &RecordingShell,
    connected: &Arc<AtomicBool>,
) -> GnomeIntegration {
    let connected = Arc::clone(connected);
    GnomeIntegration::new(
        Box::new(shell_control::extension(home, shell)),
        Box::new(move || connected.load(Ordering::SeqCst)),
    )
}

/// The key the flow hands over after the person agreed.
fn confirmed(action: IntegrationAction, state: &IntegrationState) -> Confirmed {
    let mut flow = IntegrationFlow::default();
    flow.request(action, state).expect("offered by the state");
    flow.confirm().expect("the prompt was open")
}

#[test]
fn the_state_follows_the_files_and_the_connection() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell::default();
    let connected = Arc::new(AtomicBool::new(false));
    let provider = integration(home.path(), &shell, &connected);

    let status = provider.status();
    assert_eq!(status.state, IntegrationState::Absent);
    assert_eq!(
        status.location,
        extension_dir(home.path()).display().to_string()
    );

    install_files(home.path()).unwrap();
    assert_eq!(provider.status().state, IntegrationState::Installed);
    connected.store(true, Ordering::SeqCst);
    assert_eq!(provider.status().state, IntegrationState::Connected);

    std::fs::write(installed_script(home.path()), b"// edited").unwrap();
    assert_eq!(provider.status().state, IntegrationState::Outdated);

    // Same size as the shipped file, so the size shortcut of the drift check does not decide.
    install_files(home.path()).unwrap();

    std::fs::set_permissions(
        installed_script(home.path()),
        std::fs::Permissions::from_mode(0o000),
    )
    .unwrap();
    // A superuser reads it anyway; the unreadable state is only observable for a normal user.
    if std::fs::read(installed_script(home.path())).is_err() {
        assert!(matches!(
            provider.status().state,
            IntegrationState::Unreadable(_)
        ));
    }
}

#[test]
fn installing_after_the_flow_confirmed_writes_the_shipped_files_and_asks_gnome_to_enable() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell::default();
    let provider = integration(home.path(), &shell, &Arc::new(AtomicBool::new(false)));

    let outcome = provider
        .apply(confirmed(
            IntegrationAction::Install,
            &IntegrationState::Absent,
        ))
        .unwrap();

    assert_eq!(
        outcome,
        IntegrationOutcome::Installed {
            enable_failure: None
        }
    );
    let dir = extension_dir(home.path());
    assert_eq!(
        std::fs::read(dir.join("extension.js")).unwrap(),
        SHIPPED_EXTENSION_JS
    );
    assert_eq!(
        std::fs::read(dir.join("metadata.json")).unwrap(),
        SHIPPED_METADATA
    );
    assert_eq!(shell.calls(), ["enable"]);
    assert_eq!(provider.status().state, IntegrationState::Installed);
}

#[test]
fn a_shell_that_cannot_enable_it_is_reported_not_hidden() {
    let home = tempfile::tempdir().unwrap();
    let shell = RecordingShell {
        enable_error: Some("no such extension yet"),
        ..RecordingShell::default()
    };
    let provider = integration(home.path(), &shell, &Arc::new(AtomicBool::new(false)));
    let outcome = provider
        .apply(confirmed(
            IntegrationAction::Install,
            &IntegrationState::Absent,
        ))
        .unwrap();
    assert_eq!(
        outcome,
        IntegrationOutcome::Installed {
            enable_failure: Some(
                "error-app-shell-failed: gnome-extensions: no such extension yet".to_owned(),
            )
        }
    );
}

#[test]
fn removing_disables_deletes_and_reports_the_steps_that_did_not_complete() {
    let home = tempfile::tempdir().unwrap();
    install_files(home.path()).unwrap();
    let shell = RecordingShell {
        forget_error: Some("unavailable"),
        ..RecordingShell::default()
    };
    let provider = integration(home.path(), &shell, &Arc::new(AtomicBool::new(true)));

    let outcome = provider
        .apply(confirmed(
            IntegrationAction::Remove,
            &IntegrationState::Connected,
        ))
        .unwrap();

    assert_eq!(
        outcome,
        IntegrationOutcome::Removed {
            cleanup_failures: vec!["error-app-shell-failed: gsettings: unavailable".to_owned()]
        }
    );
    assert!(!extension_dir(home.path()).exists());
    assert_eq!(shell.calls(), ["disable", "forget"]);
    assert_eq!(provider.status().state, IntegrationState::Absent);
}

#[test]
fn a_file_failure_is_a_mapped_fault_with_the_system_detail() {
    let home = tempfile::tempdir().unwrap();
    // The data directory is a file: the extension directory cannot be created under it.
    let blocked = home.path().join("data");
    std::fs::write(&blocked, b"not a directory").unwrap();
    let shell = RecordingShell::default();
    let provider = integration(&blocked, &shell, &Arc::new(AtomicBool::new(false)));

    let error = provider
        .apply(confirmed(
            IntegrationAction::Install,
            &IntegrationState::Absent,
        ))
        .expect_err("the files cannot be written");

    assert_eq!(error.fault, IntegrationFault::Files);
    assert!(!error.detail.is_empty());
    assert!(
        shell.calls().is_empty(),
        "no shell step after a failed write"
    );
}

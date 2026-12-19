// SPDX-License-Identifier: GPL-3.0-or-later
//! The systemd autostart provider over a fake service manager: the adapter is testable
//! without the application.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};

use tessera_ui::autostart::{AutostartError, AutostartProvider, AutostartState};
use tessera_ui_platform_freedesktop::autostart::{ServiceError, UNIT};

#[path = "support/autostart_fixture.rs"]
mod autostart_fixture;

use autostart_fixture::{AUTOSTART_ENTRY, FakeServiceManager, provider};

const EXECUTABLE: &str = "/usr/bin/tessera";

fn unit_in(root: &Path) -> PathBuf {
    root.join("config/systemd/user").join(UNIT)
}

#[test]
fn enabling_and_disabling_follow_the_observed_state() {
    let root = tempfile::tempdir().unwrap();
    let manager = FakeServiceManager::with_enabled(false);
    let provider = provider(&unit_in(root.path()), Path::new(EXECUTABLE), &manager);
    assert_eq!(provider.state(), AutostartState::Disabled);
    assert_eq!(provider.try_enable(), Ok(AutostartState::Enabled));
    assert!(
        root.path()
            .join("config/autostart")
            .join(&*AUTOSTART_ENTRY)
            .is_file()
    );
    assert_eq!(provider.try_disable(), Ok(AutostartState::Disabled));
    assert!(
        !root
            .path()
            .join("config/autostart")
            .join(&*AUTOSTART_ENTRY)
            .exists()
    );
}

#[test]
fn a_manager_that_refuses_is_a_typed_failure_worded_by_the_caller() {
    let root = tempfile::tempdir().unwrap();
    let refusing = FakeServiceManager::new().failing_with(None, ServiceError::ExitStatus(Some(1)));
    let error = provider(&unit_in(root.path()), Path::new(EXECUTABLE), &refusing)
        .try_enable()
        .unwrap_err();
    assert_eq!(
        error,
        AutostartError::IoFailure(ServiceError::ExitStatus(Some(1)).to_string())
    );
}

#[test]
fn a_linked_unit_is_not_enabled_and_an_accepted_enable_fails_verification() {
    let root = tempfile::tempdir().unwrap();
    let unit = unit_in(root.path());
    let linked = FakeServiceManager::new().answering("is-enabled", "linked");
    let linked = provider(&unit, Path::new(EXECUTABLE), &linked);
    assert_eq!(linked.state(), AutostartState::Disabled);
    assert!(matches!(
        linked.try_enable(),
        Err(AutostartError::VerificationFailed(_))
    ));
    let runtime = FakeServiceManager::new().answering("is-enabled", "linked-runtime");
    assert_eq!(
        provider(&unit, Path::new(EXECUTABLE), &runtime).state(),
        AutostartState::Disabled
    );
}

#[test]
fn a_manager_that_outlives_its_bound_is_a_timeout_failure() {
    let root = tempfile::tempdir().unwrap();
    let hanging = FakeServiceManager::new().failing_with(None, ServiceError::Timeout);
    assert_eq!(
        provider(&unit_in(root.path()), Path::new(EXECUTABLE), &hanging).try_enable(),
        Err(AutostartError::IoFailure(ServiceError::Timeout.to_string()))
    );
}

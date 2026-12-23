// SPDX-License-Identifier: Elastic-2.0
//! The bundle launcher through an injected process runner.

use std::cell::RefCell;

use tessera_app_test_support::assert_eq;
use tessera_app_test_support::launcher::assert_launcher_contract;
use tessera_core::model::IdentityField;
use tessera_core::saved_session::{AppKey, LaunchError, LaunchHandle, Launcher, Resolution};
use tessera_pro::launcher::{BundleLauncher, ProcessRunner};

/// Answers every run with one exit code and records the command lines.
struct FakeRunner {
    exit: std::io::Result<Option<i32>>,
    runs: RefCell<Vec<Vec<String>>>,
}

impl FakeRunner {
    fn exiting(exit: std::io::Result<Option<i32>>) -> Self {
        Self {
            exit,
            runs: RefCell::default(),
        }
    }
}

impl ProcessRunner for &FakeRunner {
    fn run(&self, program: &str, args: &[&str]) -> std::io::Result<Option<i32>> {
        self.runs.borrow_mut().push(
            std::iter::once(program)
                .chain(args.iter().copied())
                .map(str::to_owned)
                .collect(),
        );
        match &self.exit {
            Ok(code) => Ok(*code),
            Err(error) => Err(std::io::Error::from(error.kind())),
        }
    }
}

fn key(field: IdentityField, value: &str) -> AppKey {
    AppKey {
        field,
        value: value.into(),
    }
}

fn text_edit() -> LaunchHandle {
    LaunchHandle::Activate("com.apple.TextEdit".into())
}

#[test]
fn the_launcher_keeps_the_contract() {
    let runner = FakeRunner::exiting(Ok(Some(0)));
    assert_launcher_contract(
        &BundleLauncher::new(&runner),
        &key(IdentityField::BundleId, "com.apple.TextEdit"),
    );
    assert_eq!(*runner.runs.borrow(), Vec::<Vec<String>>::new());
}

#[test]
fn a_bundle_id_resolves_to_its_activation() {
    let runner = FakeRunner::exiting(Ok(Some(0)));
    assert_eq!(
        BundleLauncher::new(&runner).resolve(&key(IdentityField::BundleId, "com.apple.TextEdit")),
        Resolution::Launchable(text_edit())
    );
}

#[test]
fn other_identities_and_tessera_itself_are_not_found() {
    let runner = FakeRunner::exiting(Ok(Some(0)));
    let launcher = BundleLauncher::new(&runner);
    for app in [
        key(IdentityField::ProcessName, "TextEdit"),
        key(IdentityField::AppId, "com.apple.TextEdit"),
        key(IdentityField::BundleId, "app.tesseratiling.Tessera"),
    ] {
        assert_eq!(launcher.resolve(&app), Resolution::NotFound, "{app:?}");
    }
}

#[test]
fn a_launch_opens_the_bundle_by_id() {
    let runner = FakeRunner::exiting(Ok(Some(0)));
    assert_eq!(BundleLauncher::new(&runner).launch(&text_edit()), Ok(()));
    assert_eq!(
        *runner.runs.borrow(),
        vec![vec![
            "/usr/bin/open".to_owned(),
            "-b".to_owned(),
            "com.apple.TextEdit".to_owned()
        ]]
    );
}

#[test]
fn a_failing_open_means_the_bundle_is_not_installed() {
    let runner = FakeRunner::exiting(Ok(Some(1)));
    assert_eq!(
        BundleLauncher::new(&runner).launch(&text_edit()),
        Err(LaunchError::NotFound)
    );
}

#[test]
fn open_that_cannot_run_is_a_failure() {
    let runner = FakeRunner::exiting(Err(std::io::ErrorKind::PermissionDenied.into()));
    assert_eq!(
        BundleLauncher::new(&runner).launch(&text_edit()),
        Err(LaunchError::Failed(std::io::ErrorKind::PermissionDenied))
    );
}

#[test]
fn a_command_is_never_run_on_macos() {
    let runner = FakeRunner::exiting(Ok(Some(0)));
    assert_eq!(
        BundleLauncher::new(&runner).launch(&LaunchHandle::Command(vec!["/bin/sh".into()])),
        Err(LaunchError::Unsupported)
    );
    assert_eq!(*runner.runs.borrow(), Vec::<Vec<String>>::new());
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The `Launcher` contract on the fake and on the explicit unsupported launcher.

use tessera_app_test_support::assert_eq;
use tessera_app_test_support::launcher::{FakeLauncher, assert_launcher_contract};
use tessera_core::model::IdentityField;
use tessera_core::saved_session::{
    AppKey, LaunchError, LaunchHandle, Launcher, Resolution, UnsupportedLauncher,
};

fn key(field: IdentityField, value: &str) -> AppKey {
    AppKey {
        field,
        value: value.into(),
    }
}

fn editor() -> LaunchHandle {
    LaunchHandle::Command(vec!["gedit".into(), "--new-window".into()])
}

#[test]
fn the_fake_keeps_the_contract() {
    let launcher = FakeLauncher::default()
        .with_app(key(IdentityField::AppId, "org.gnome.TextEditor"), editor());
    assert_launcher_contract(
        &launcher,
        &key(IdentityField::AppId, "org.gnome.TextEditor"),
    );
}

#[test]
fn the_fake_resolves_only_known_applications_and_records_launches() {
    let known = key(IdentityField::WmClass, "Gedit");
    let launcher = FakeLauncher::default().with_app(known.clone(), editor());
    assert_eq!(launcher.resolve(&known), Resolution::Launchable(editor()));
    assert_eq!(
        launcher.resolve(&key(IdentityField::WmClass, "Missing")),
        Resolution::NotFound
    );
    assert_eq!(launcher.launch(&editor()), Ok(()));
    assert_eq!(launcher.launched(), vec![editor()]);
}

#[test]
fn a_failing_launch_is_reported_and_still_recorded() {
    let known = key(IdentityField::BundleId, "com.apple.TextEdit");
    let handle = LaunchHandle::Activate("com.apple.TextEdit".into());
    let launcher = FakeLauncher::default()
        .with_app(known, handle.clone())
        .failing_with(LaunchError::NotFound);
    assert_eq!(launcher.launch(&handle), Err(LaunchError::NotFound));
    assert_eq!(launcher.launched(), vec![handle]);
}

#[test]
fn the_unsupported_launcher_resolves_nothing_and_launches_nothing() {
    let launcher = UnsupportedLauncher;
    assert_eq!(
        launcher.resolve(&key(
            IdentityField::AppUserModelId,
            "Microsoft.WindowsNotepad"
        )),
        Resolution::Unsupported
    );
    assert_eq!(launcher.launch(&editor()), Err(LaunchError::Unsupported));
}

// SPDX-License-Identifier: Elastic-2.0
//! The desktop-entry launcher over temporary XDG data folders.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use rstest::rstest;
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::launcher::assert_launcher_contract;
use tessera_core::model::IdentityField;
use tessera_core::saved_session::{AppKey, LaunchError, LaunchHandle, Launcher, Resolution};
use tessera_pro::launcher::DesktopEntryLauncher;

struct Folders {
    _root: tempfile::TempDir,
    user: PathBuf,
    system: PathBuf,
    bin: PathBuf,
}

impl Folders {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let [user, system, bin] =
            ["user/applications", "system/applications", "bin"].map(|dir| root.path().join(dir));
        for dir in [&user, &system, &bin] {
            std::fs::create_dir_all(dir).unwrap();
        }
        Self {
            _root: root,
            user,
            system,
            bin,
        }
    }

    fn launcher(&self) -> DesktopEntryLauncher {
        DesktopEntryLauncher::new(
            vec![self.user.clone(), self.system.clone()],
            vec![self.bin.clone()],
        )
    }

    fn program(&self, name: &str) -> PathBuf {
        let path = self.bin.join(name);
        std::fs::write(&path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }
}

fn entry(dir: &Path, id: &str, fields: &str) {
    std::fs::write(
        dir.join(format!("{id}.desktop")),
        format!("[Desktop Entry]\nType=Application\nName={id}\n{fields}\n"),
    )
    .unwrap();
}

fn key(field: IdentityField, value: &str) -> AppKey {
    AppKey {
        field,
        value: value.into(),
    }
}

fn command(args: &[&str]) -> Resolution {
    Resolution::Launchable(LaunchHandle::Command(
        args.iter().map(|arg| (*arg).to_owned()).collect(),
    ))
}

#[test]
fn the_launcher_keeps_the_contract() {
    let folders = Folders::new();
    entry(
        &folders.system,
        "org.gnome.TextEditor",
        "Exec=gnome-text-editor %U",
    );
    assert_launcher_contract(
        &folders.launcher(),
        &key(IdentityField::AppId, "org.gnome.TextEditor"),
    );
}

#[test]
fn an_app_id_resolves_to_the_entry_command_without_its_field_codes() {
    let folders = Folders::new();
    entry(
        &folders.system,
        "org.gnome.TextEditor",
        "Exec=gnome-text-editor --new-window %U",
    );
    assert_eq!(
        folders
            .launcher()
            .resolve(&key(IdentityField::AppId, "org.gnome.TextEditor")),
        command(&["gnome-text-editor", "--new-window"])
    );
}

#[test]
fn a_window_class_resolves_through_startup_wm_class() {
    let folders = Folders::new();
    entry(
        &folders.system,
        "xfce4-terminal",
        "Exec=xfce4-terminal\nStartupWMClass=Xfce4-terminal",
    );
    assert_eq!(
        folders
            .launcher()
            .resolve(&key(IdentityField::WmClass, "Xfce4-terminal")),
        command(&["xfce4-terminal"])
    );
}

#[test]
fn the_user_entry_wins_over_the_system_entry() {
    let folders = Folders::new();
    entry(&folders.user, "org.gnome.TextEditor", "Exec=my-editor");
    entry(
        &folders.system,
        "org.gnome.TextEditor",
        "Exec=gnome-text-editor",
    );
    assert_eq!(
        folders
            .launcher()
            .resolve(&key(IdentityField::AppId, "org.gnome.TextEditor")),
        command(&["my-editor"])
    );
}

#[rstest]
#[case::hidden_by_the_user("Exec=editor", Some("Hidden=true"))]
#[case::no_display("Exec=editor\nNoDisplay=true", None)]
#[case::hidden("Exec=editor\nHidden=true", None)]
#[case::try_exec_missing("Exec=editor\nTryExec=editor-absent", None)]
#[case::deprecated_field_code("Exec=editor %d", None)]
#[case::no_exec("Comment=nothing to run", None)]
fn an_entry_that_cannot_be_launched_is_not_found(#[case] system: &str, #[case] user: Option<&str>) {
    let folders = Folders::new();
    entry(&folders.system, "org.example.Editor", system);
    if let Some(user) = user {
        entry(&folders.user, "org.example.Editor", user);
    }
    assert_eq!(
        folders
            .launcher()
            .resolve(&key(IdentityField::AppId, "org.example.Editor")),
        Resolution::NotFound
    );
}

#[test]
fn try_exec_is_found_on_the_program_path_or_as_an_absolute_path() {
    let folders = Folders::new();
    let absolute = folders.program("editor-two");
    folders.program("editor-one");
    entry(
        &folders.system,
        "org.example.One",
        "Exec=editor-one\nTryExec=editor-one",
    );
    entry(
        &folders.system,
        "org.example.Two",
        &format!("Exec=editor-two\nTryExec={}", absolute.display()),
    );
    let launcher = folders.launcher();
    assert_eq!(
        launcher.resolve(&key(IdentityField::AppId, "org.example.One")),
        command(&["editor-one"])
    );
    assert_eq!(
        launcher.resolve(&key(IdentityField::AppId, "org.example.Two")),
        command(&["editor-two"])
    );
}

#[test]
fn a_dbus_activatable_entry_is_activated_by_its_id() {
    let folders = Folders::new();
    entry(
        &folders.system,
        "org.gnome.Nautilus",
        "Exec=nautilus --new-window\nDBusActivatable=true",
    );
    assert_eq!(
        folders
            .launcher()
            .resolve(&key(IdentityField::AppId, "org.gnome.Nautilus")),
        Resolution::Launchable(LaunchHandle::Activate("org.gnome.Nautilus".into()))
    );
}

#[rstest]
#[case::not_installed(IdentityField::AppId, "org.example.Absent")]
#[case::process_name(IdentityField::ProcessName, "gnome-text-editor")]
#[case::tessera_itself(IdentityField::AppId, "app.tesseratiling.Tessera")]
#[case::bundle_id(IdentityField::BundleId, "org.gnome.TextEditor")]
fn identities_a_desktop_entry_never_launches(#[case] field: IdentityField, #[case] value: &str) {
    let folders = Folders::new();
    entry(
        &folders.system,
        "org.gnome.TextEditor",
        "Exec=gnome-text-editor",
    );
    entry(&folders.system, "app.tesseratiling.Tessera", "Exec=tessera");
    assert_eq!(
        folders.launcher().resolve(&key(field, value)),
        Resolution::NotFound
    );
}

#[test]
fn a_command_is_spawned_directly_and_a_missing_program_is_not_found() {
    let folders = Folders::new();
    let launcher = folders.launcher();
    assert_eq!(
        launcher.launch(&LaunchHandle::Command(vec!["true".into()])),
        Ok(())
    );
    assert_eq!(
        launcher.launch(&LaunchHandle::Command(vec![
            "tessera-test-absent-program".into()
        ])),
        Err(LaunchError::NotFound)
    );
}

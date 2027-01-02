// SPDX-License-Identifier: GPL-3.0-or-later
//! Autostart desktop entry integration tests under isolated XDG_CONFIG_HOME.
//!
//! Exercises manipulation, creation, migration, atomic writes, and cleanup
//! of the .desktop autostart file without touching real host session files.

use std::fs;
use std::path::PathBuf;

use tessera_app::cli::service_cli::shipped;
use tessera_app::{AUTOSTART_ENTRY, AppError, DESKTOP_ENTRY, bundled_data_dir};
use tessera_ui_linux_test_support::freedesktop::FakeServiceManager;
use tessera_ui_platform_freedesktop::DesktopEntry;
use tessera_ui_platform_freedesktop::autostart::{
    UNIT, is_autostart_enabled_with, set_autostart_enabled,
};

#[allow(unused_imports)]
use crate::service_manager_fake;

use service_manager_fake::paths;

/// Pins `TESSERA_BUNDLED_DATA_DIR` to the runtime manifest data directory for one
/// test and restores it after, so a replay from an archive on another host reads
/// the guest checkout through the production `bundled_data_dir()` chain.
struct BundledDataDirPin {
    previous: Option<std::ffi::OsString>,
}

impl BundledDataDirPin {
    fn runtime_manifest_data() -> Self {
        let manifest = std::env::var("CARGO_MANIFEST_DIR")
            .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string());
        let previous = std::env::var_os(tessera_app::BUNDLED_DATA_DIR_ENV);
        // SAFETY: single-threaded test setup; the pin restores the previous value on drop.
        unsafe {
            std::env::set_var(
                tessera_app::BUNDLED_DATA_DIR_ENV,
                PathBuf::from(manifest).join("data"),
            );
        }
        Self { previous }
    }
}

impl Drop for BundledDataDirPin {
    fn drop(&mut self) {
        match self.previous.take() {
            Some(value) => {
                // SAFETY: single-threaded test teardown; restores the value this pin saved.
                unsafe { std::env::set_var(tessera_app::BUNDLED_DATA_DIR_ENV, value) }
            }
            None => {
                // SAFETY: single-threaded test teardown; removes only the variable this pin set.
                unsafe { std::env::remove_var(tessera_app::BUNDLED_DATA_DIR_ENV) }
            }
        }
    }
}

struct TestXdgEnv {
    _temp: tempfile::TempDir,
    unit_path: PathBuf,
    autostart_dir: PathBuf,
    autostart_desktop: PathBuf,
    executable: PathBuf,
}

impl TestXdgEnv {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("create temp dir");
        let config_home = temp.path().join("config");
        let unit_path = config_home.join("systemd").join("user").join(UNIT);
        let autostart_dir = config_home.join("autostart");
        let autostart_desktop = autostart_dir.join(AUTOSTART_ENTRY);
        let executable = temp.path().join("bin").join("tessera");

        fs::create_dir_all(unit_path.parent().unwrap()).expect("create systemd/user");
        fs::create_dir_all(executable.parent().unwrap()).expect("create bin dir");
        fs::write(&executable, "#!/bin/sh\n").expect("write fake executable");

        Self {
            _temp: temp,
            unit_path,
            autostart_dir,
            autostart_desktop,
            executable,
        }
    }
}

#[test]
fn test_enable_autostart_creates_desktop_file_in_isolated_xdg_config_home() {
    let env = TestXdgEnv::new();
    let manager = FakeServiceManager::with_enabled(false).installed();

    assert!(!env.autostart_desktop.exists());

    set_autostart_enabled(
        true,
        &paths(&env.unit_path, &env.executable),
        &shipped(),
        &manager,
    )
    .expect("enable autostart");

    assert!(
        env.autostart_desktop.is_file(),
        "autostart .desktop must be created in isolated $XDG_CONFIG_HOME/autostart"
    );

    let content = fs::read_to_string(&env.autostart_desktop).expect("read autostart file");
    let entry = DesktopEntry::parse(&content).expect("parse valid desktop entry");

    assert_eq!(entry.entry_type().unwrap(), "Application");
    assert_eq!(entry.get("Name"), Some("Tessera"));
    let exec = entry.get("Exec").expect("Exec entry must be present");
    assert!(
        exec.contains("--autostart"),
        "Exec line must include --autostart: {exec}"
    );
    assert!(
        exec.contains(&env.executable.to_string_lossy().to_string()),
        "Exec line must point to configured executable: {exec}"
    );

    let is_enabled = is_autostart_enabled_with(&manager).expect("query status");
    assert!(is_enabled);
}

#[test]
fn test_disable_autostart_removes_desktop_file_and_preserves_foreign_entries() {
    let env = TestXdgEnv::new();
    let manager = FakeServiceManager::with_enabled(true).installed();

    // Initial enable
    set_autostart_enabled(
        true,
        &paths(&env.unit_path, &env.executable),
        &shipped(),
        &manager,
    )
    .expect("enable autostart");
    assert!(env.autostart_desktop.exists());

    // Add a foreign desktop entry in the same autostart directory
    let foreign_file = env.autostart_dir.join("other-app.desktop");
    fs::write(
        &foreign_file,
        "[Desktop Entry]\nType=Application\nName=OtherApp\nExec=otherapp\n",
    )
    .expect("write foreign desktop entry");

    // Disable autostart
    set_autostart_enabled(
        false,
        &paths(&env.unit_path, &env.executable),
        &shipped(),
        &manager,
    )
    .expect("disable autostart");

    assert!(
        !env.autostart_desktop.exists(),
        "Tessera autostart .desktop file must be removed when disabled"
    );
    assert!(
        foreign_file.exists(),
        "Foreign desktop entry must not be touched"
    );

    let is_enabled = is_autostart_enabled_with(&manager).expect("query status");
    assert!(!is_enabled);
}

#[test]
fn test_enable_removes_stray_menu_entry_copy_from_autostart_directory() {
    let env = TestXdgEnv::new();
    let manager = FakeServiceManager::with_enabled(false).installed();

    fs::create_dir_all(&env.autostart_dir).expect("create autostart dir");
    let menu_copy = env.autostart_dir.join(DESKTOP_ENTRY);
    let _data_dir = BundledDataDirPin::runtime_manifest_data();
    let original_menu = bundled_data_dir().join(DESKTOP_ENTRY);
    fs::copy(&original_menu, &menu_copy).expect("copy menu entry into autostart");
    assert!(menu_copy.exists());

    set_autostart_enabled(
        true,
        &paths(&env.unit_path, &env.executable),
        &shipped(),
        &manager,
    )
    .expect("enable autostart");

    assert!(
        !menu_copy.exists(),
        "Stray menu entry copy must be purged from autostart directory"
    );
    assert!(env.autostart_desktop.exists());
}

#[test]
fn test_enable_migrates_existing_autostart_entry_when_executable_path_changes() {
    let env = TestXdgEnv::new();
    let manager = FakeServiceManager::with_enabled(true).installed();

    fs::create_dir_all(&env.autostart_dir).expect("create autostart dir");
    let old_content = "[Desktop Entry]\n\
         Type=Application\n\
         Name=Tessera\n\
         Comment=Tiling window manager daemon\n\
         Exec=\"/old/path/tessera\" --autostart\n\
         Icon=app.tesseratiling.Tessera\n\
         OnlyShowIn=XFCE;\n\
         X-Custom-User-Key=preserved\n";
    fs::write(&env.autostart_desktop, old_content).expect("write existing autostart entry");

    set_autostart_enabled(
        true,
        &paths(&env.unit_path, &env.executable),
        &shipped(),
        &manager,
    )
    .expect("enable autostart and migrate");

    let migrated = fs::read_to_string(&env.autostart_desktop).expect("read migrated file");
    assert!(
        migrated.contains(&format!(
            "Exec=\"{}\" --autostart",
            env.executable.display()
        )),
        "Exec must be migrated to current executable: {migrated}"
    );
    assert!(
        migrated.contains("X-Custom-User-Key=preserved"),
        "Custom keys must be preserved across migration: {migrated}"
    );
}

#[test]
fn test_enable_refuses_to_overwrite_foreign_autostart_entry() {
    let env = TestXdgEnv::new();
    let manager = FakeServiceManager::with_enabled(false).installed();

    fs::create_dir_all(&env.autostart_dir).expect("create autostart dir");
    let foreign_content =
        "[Desktop Entry]\nType=Application\nName=NotTessera\nExec=something_else\n";
    fs::write(&env.autostart_desktop, foreign_content).expect("write foreign entry");

    let result = set_autostart_enabled(
        true,
        &paths(&env.unit_path, &env.executable),
        &shipped(),
        &manager,
    );
    assert!(
        result.is_err(),
        "Overwriting foreign autostart file must be refused"
    );

    let content_after = fs::read_to_string(&env.autostart_desktop).expect("read file");
    assert_eq!(
        content_after, foreign_content,
        "Foreign file content must not be modified"
    );
}

#[test]
fn failed_enable_during_migration_restores_the_previous_entry_and_stays_off() {
    let env = TestXdgEnv::new();
    let manager = FakeServiceManager::with_enabled(false)
        .installed()
        .failing_on("enable");

    fs::create_dir_all(&env.autostart_dir).expect("create autostart dir");
    let original = "[Desktop Entry]\nType=Application\nName=Tessera\nIcon=app.tesseratiling.Tessera\nExec=\"/opt/old-tessera/tessera\" --autostart\nOnlyShowIn=XFCE;\nX-Custom-User=keep\n";
    fs::write(&env.autostart_desktop, original).expect("write stale entry");

    let original_unit = "[Unit]\nDescription=Tessera Pre-migration\n";
    fs::write(&env.unit_path, original_unit).expect("write unit");

    let error = AppError::from(
        set_autostart_enabled(
            true,
            &paths(&env.unit_path, &env.executable),
            &shipped(),
            &manager,
        )
        .expect_err("a failing systemctl enable must surface"),
    );
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::SERVICE_COMMAND_ERROR
    );
    assert_eq!(error.detail(), Some("simulated systemctl failure"));

    let restored = fs::read_to_string(&env.autostart_desktop).expect("read entry");
    assert_eq!(
        restored, original,
        "a failed enable must restore the pre-migration entry byte for byte"
    );
    let restored_unit = fs::read_to_string(&env.unit_path).expect("read unit");
    assert_eq!(
        restored_unit, original_unit,
        "a failed enable must keep the pre-existing unit file byte for byte"
    );
    assert!(
        !is_autostart_enabled_with(&manager).expect("query status"),
        "the autostart preference must stay off when enabling fails"
    );
    assert_eq!(
        manager.executed.borrow().as_slice(),
        &[vec!["enable".to_string(), UNIT.to_string()]],
        "only the failing enable may have been attempted"
    );
}

#[test]
fn failed_enable_of_a_fresh_entry_leaves_zero_artifacts() {
    let env = TestXdgEnv::new();
    let manager = FakeServiceManager::with_enabled(false)
        .installed()
        .failing_on("enable");

    assert!(!env.autostart_desktop.exists());
    assert!(!env.unit_path.exists());

    let error = AppError::from(
        set_autostart_enabled(
            true,
            &paths(&env.unit_path, &env.executable),
            &shipped(),
            &manager,
        )
        .expect_err("a failing systemctl enable must surface"),
    );
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::SERVICE_COMMAND_ERROR
    );
    assert_eq!(error.detail(), Some("simulated systemctl failure"));

    assert!(
        !env.autostart_desktop.exists(),
        "a failed fresh enable must not leave an entry behind"
    );
    assert!(
        !env.unit_path.exists(),
        "a failed fresh enable must not leave a unit file behind"
    );
    assert_eq!(
        manager.executed.borrow().as_slice(),
        &[vec!["enable".to_string(), UNIT.to_string()]],
        "only the failing enable may have been attempted"
    );
    assert!(
        !is_autostart_enabled_with(&manager).expect("query status"),
        "the autostart preference must stay off when enabling fails"
    );
}

#[test]
fn failed_disable_keeps_the_entry_and_the_enabled_state() {
    let env = TestXdgEnv::new();
    let manager = FakeServiceManager::with_enabled(true)
        .installed()
        .failing_on("disable");

    fs::create_dir_all(&env.autostart_dir).expect("create autostart dir");
    let original = "[Desktop Entry]\nType=Application\nName=Tessera\nIcon=app.tesseratiling.Tessera\nExec=\"/usr/bin/tessera\" --autostart\n";
    fs::write(&env.autostart_desktop, original).expect("write entry");

    let original_unit = "[Unit]\nDescription=Tessera\n";
    fs::write(&env.unit_path, original_unit).expect("write unit");

    let error = AppError::from(
        set_autostart_enabled(
            false,
            &paths(&env.unit_path, &env.executable),
            &shipped(),
            &manager,
        )
        .expect_err("a failing systemctl disable must surface"),
    );
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::SERVICE_COMMAND_ERROR
    );
    assert_eq!(error.detail(), Some("simulated systemctl failure"));

    let kept = fs::read_to_string(&env.autostart_desktop).expect("read entry");
    assert_eq!(kept, original, "a failed disable must not remove the entry");
    let kept_unit = fs::read_to_string(&env.unit_path).expect("read unit");
    assert_eq!(
        kept_unit, original_unit,
        "a failed disable must not remove or modify the unit file"
    );
    assert_eq!(
        manager.executed.borrow().as_slice(),
        &[vec!["disable".to_string(), UNIT.to_string()]],
        "only the failing disable may have been attempted"
    );
    assert!(
        is_autostart_enabled_with(&manager).expect("query status"),
        "the autostart preference must stay on when disabling fails"
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The XDG autostart entry and the systemd user unit, enabled and disabled as one, over a
//! fake service manager: nothing here contacts systemd or touches the user's files. Also the
//! unit that is rendered and the `systemctl --user` states and verbs the mechanism handles.
#![cfg(target_os = "linux")]

use std::path::Path;

use tessera_ui::autostart::{
    AUTOSTART_ARG, AutostartError, AutostartProvider, AutostartState, CONTROLLER_PROGRAM,
};
use tessera_ui::{APP_NAME, APPLICATION_ID};
use tessera_ui_platform_freedesktop::autostart::{
    AutostartPaths, ServiceError, ServiceManager, ServiceVerb, UNIT, execute,
    is_autostart_enabled_with, render_unit, set_autostart_enabled,
};

#[path = "support/autostart_fixture.rs"]
mod autostart_fixture;

use autostart_fixture::{
    AUTOSTART_ENTRY, FakeServiceManager, MENU_ENTRY, NO_DATA_DIR, SHIPPED, paths, provider,
};

/// Toggles through the autostart provider, backed by `manager`.
fn toggle_autostart_with(
    unit: &Path,
    exe: &Path,
    manager: &FakeServiceManager,
) -> Result<bool, AutostartError> {
    provider(unit, exe, manager)
        .try_toggle()
        .map(|state| state == AutostartState::Enabled)
}

/// A Tessera-managed autostart entry whose `Exec=` points at `executable`.
///
/// Mirrors the shipped entry so a moved or upgraded binary produces exactly the
/// situation this suite covers: the identity keys stay Tessera's while the
/// executable path is stale.
fn managed_autostart_entry(executable: &str) -> String {
    SHIPPED.autostart_entry.replace(
        "Exec=tessera --autostart",
        &format!("Exec=\"{executable}\" --autostart"),
    )
}

fn write_autostart_entry(temp: &tempfile::TempDir, contents: &str) -> std::path::PathBuf {
    let desktop = temp.path().join("autostart").join(&*AUTOSTART_ENTRY);
    std::fs::create_dir_all(desktop.parent().unwrap()).unwrap();
    std::fs::write(&desktop, contents).unwrap();
    desktop
}

#[test]
fn toggle_autostart_queries_then_switches_state() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let desktop = temp.path().join("autostart").join(&*AUTOSTART_ENTRY);
    let exe = Path::new("/opt/Tessera app/tessera");

    // Case 1: Was disabled -> toggle enables it
    let manager_disabled = FakeServiceManager::with_enabled(false);
    let outcome = toggle_autostart_with(&unit_path, exe, &manager_disabled).unwrap();
    assert!(outcome);
    assert!(unit_path.exists());
    assert_eq!(
        *manager_disabled.executed.borrow(),
        vec![
            vec!["daemon-reload".to_string()],
            vec!["enable".to_string(), UNIT.to_string()]
        ]
    );
    let contents = std::fs::read_to_string(&desktop).unwrap();
    assert!(
        contents
            .lines()
            .any(|line| line == "Exec=\"/opt/Tessera app/tessera\" --autostart")
    );
    assert!(!contents.contains("X-XFCE-Autostart-Override"));

    // Case 2: Was enabled -> toggle disables it and removes the entry
    let manager_enabled = FakeServiceManager::with_enabled(true);
    let outcome = toggle_autostart_with(&unit_path, exe, &manager_enabled).unwrap();
    assert!(!outcome);
    assert_eq!(
        *manager_enabled.executed.borrow(),
        vec![vec!["disable".to_string(), UNIT.to_string()]]
    );
    assert!(!desktop.exists());

    // Case 3: Connection failure during toggle -> error propagated, no enable/disable run
    let manager_error =
        FakeServiceManager::with_query(Err(ServiceError::Detail("Connection refused".into())));
    assert!(toggle_autostart_with(&unit_path, exe, &manager_error).is_err());
    assert!(manager_error.executed.borrow().is_empty());
}

#[test]
fn autostart_escapes_desktop_exec_reserved_characters() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = temp.path().join("autostart").join(&*AUTOSTART_ENTRY);
    let exe = Path::new("/opt/a\\b\"c$d`e%f/tessera");
    let manager = FakeServiceManager::default();
    set_autostart_enabled(true, &paths(&unit, exe), &SHIPPED, &manager).unwrap();
    let contents = std::fs::read_to_string(&desktop).unwrap();
    assert!(
        contents
            .lines()
            .any(|line| line == r#"Exec="/opt/a\\\\b\\"c\\$d\\`e%%f/tessera" --autostart"#)
    );
    set_autostart_enabled(false, &paths(&unit, exe), &SHIPPED, &manager).unwrap();
    assert!(!desktop.exists());
}

#[test]
fn autostart_exec_round_trips_through_a_freedesktop_parser() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = temp.path().join("autostart").join(&*AUTOSTART_ENTRY);
    // `%` is covered byte for byte above: the parser keeps `%%` instead of collapsing it.
    let exe = "/opt/my \"app\"/a\\b$c`d/tessera";
    let manager = FakeServiceManager::default();
    set_autostart_enabled(true, &paths(&unit, Path::new(exe)), &SHIPPED, &manager).unwrap();
    let contents = std::fs::read_to_string(&desktop).unwrap();
    let entry =
        freedesktop_desktop_entry::DesktopEntry::from_str(&desktop, &contents, None::<&[&str]>)
            .unwrap();
    assert_eq!(entry.parse_exec().unwrap(), [exe, "--autostart"]);
}

#[test]
fn autostart_preserves_foreign_desktop_entry() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = write_autostart_entry(&temp, "foreign");
    let manager = FakeServiceManager::default();
    for enabled in [true, false] {
        assert!(
            set_autostart_enabled(
                enabled,
                &paths(&unit, Path::new("/usr/bin/tessera")),
                &SHIPPED,
                &manager
            )
            .is_err()
        );
    }
    assert_eq!(std::fs::read_to_string(desktop).unwrap(), "foreign");
    assert!(manager.executed.borrow().is_empty());
}

#[test]
fn unavailable_systemd_is_reported_without_writing_a_unit_or_running_commands() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::with_query(Err(ServiceError::Detail(
        "Failed to connect to bus".into(),
    )));

    assert!(toggle_autostart_with(&unit_path, Path::new("/usr/bin/tessera"), &manager).is_err());
    assert!(!unit_path.exists());
    assert!(manager.executed.borrow().is_empty());
}

#[test]
fn set_autostart_enabled_true_installs_unit_when_missing_and_enables() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::default();
    let exe = Path::new("/usr/bin/tessera");

    assert!(!unit_path.exists());
    set_autostart_enabled(true, &paths(&unit_path, exe), &SHIPPED, &manager).unwrap();

    assert!(unit_path.exists());
    assert_eq!(
        std::fs::read_to_string(&unit_path).unwrap(),
        render_unit(&SHIPPED, Path::new(NO_DATA_DIR), exe).unwrap()
    );

    assert_eq!(
        *manager.executed.borrow(),
        vec![
            vec!["daemon-reload".to_string()],
            vec!["enable".to_string(), UNIT.to_string()]
        ]
    );
}

#[test]
fn set_autostart_enabled_true_preserves_existing_custom_unit() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    std::fs::create_dir_all(unit_path.parent().unwrap()).unwrap();
    std::fs::write(&unit_path, "# Custom user unit").unwrap();

    let manager = FakeServiceManager::default();
    let exe = Path::new("/usr/bin/tessera");

    set_autostart_enabled(true, &paths(&unit_path, exe), &SHIPPED, &manager).unwrap();

    // Custom content must be preserved without overwrite
    assert_eq!(
        std::fs::read_to_string(&unit_path).unwrap(),
        "# Custom user unit"
    );

    // Only enable should be executed, no install/daemon-reload
    assert_eq!(
        *manager.executed.borrow(),
        vec![vec!["enable".to_string(), UNIT.to_string()]]
    );
}

#[test]
fn set_autostart_enabled_true_does_not_install_local_unit_if_system_unit_already_exists() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::with_unit_exists(true);
    let exe = Path::new("/usr/bin/tessera");

    assert!(!unit_path.exists());
    set_autostart_enabled(true, &paths(&unit_path, exe), &SHIPPED, &manager).unwrap();

    // Must NOT write local unit if unit is already provided by system
    assert!(!unit_path.exists());
    assert_eq!(
        *manager.executed.borrow(),
        vec![vec!["enable".to_string(), UNIT.to_string()]]
    );
}

#[test]
fn set_autostart_enabled_false_only_disables_without_touching_files() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    std::fs::create_dir_all(unit_path.parent().unwrap()).unwrap();
    std::fs::write(&unit_path, "# Existing unit").unwrap();

    let manager = FakeServiceManager::default();
    let exe = Path::new("/usr/bin/tessera");

    set_autostart_enabled(false, &paths(&unit_path, exe), &SHIPPED, &manager).unwrap();

    assert!(unit_path.exists());
    assert_eq!(
        std::fs::read_to_string(&unit_path).unwrap(),
        "# Existing unit"
    );
    assert_eq!(
        *manager.executed.borrow(),
        vec![vec!["disable".to_string(), UNIT.to_string()]]
    );
}

#[test]
fn set_autostart_enabled_false_keeps_unit_enabled_when_entry_cannot_be_removed() {
    use std::os::unix::fs::PermissionsExt;

    // A read-only autostart directory (for example on a read-only home)
    // makes the entry impossible to remove, so the unit must stay enabled.
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let autostart_dir = temp.path().join("autostart");
    let desktop = autostart_dir.join(&*AUTOSTART_ENTRY);
    std::fs::create_dir_all(unit_path.parent().unwrap()).unwrap();
    let exe = Path::new("/usr/bin/tessera");
    set_autostart_enabled(
        true,
        &paths(&unit_path, exe),
        &SHIPPED,
        &FakeServiceManager::default(),
    )
    .unwrap();
    assert!(desktop.exists());

    let original = std::fs::metadata(&autostart_dir).unwrap().permissions();
    std::fs::set_permissions(&autostart_dir, std::fs::Permissions::from_mode(0o555)).unwrap();
    let probe = autostart_dir.join(".permission-probe");
    let is_root = std::fs::write(&probe, b"probe").is_ok();
    let _ = std::fs::remove_file(&probe);
    if is_root {
        std::fs::set_permissions(&autostart_dir, original.clone()).unwrap();
    }
    assert!(
        !is_root,
        "needs a non-root user: root ignores the 0o555 mode, so the removal cannot fail"
    );

    let manager = FakeServiceManager::default();
    let result = set_autostart_enabled(false, &paths(&unit_path, exe), &SHIPPED, &manager);
    std::fs::set_permissions(&autostart_dir, original).unwrap();

    assert!(result.is_err());
    assert!(
        manager.executed.borrow().is_empty(),
        "the unit must not be disabled when the entry cannot be removed"
    );
    assert!(desktop.exists());
}

#[test]
fn set_autostart_enabled_false_keeps_unit_enabled_when_menu_copy_cannot_be_read() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let autostart_dir = temp.path().join("autostart");
    let desktop = autostart_dir.join(&*AUTOSTART_ENTRY);
    let menu = autostart_dir.join(&*MENU_ENTRY);
    std::fs::create_dir_all(unit_path.parent().unwrap()).unwrap();
    let exe = Path::new("/usr/bin/tessera");
    set_autostart_enabled(
        true,
        &paths(&unit_path, exe),
        &SHIPPED,
        &FakeServiceManager::default(),
    )
    .unwrap();
    let before = std::fs::read_to_string(&desktop).unwrap();
    // A directory where the menu copy belongs cannot be read as a file, so the
    // disable must fail before the unit is touched.
    std::fs::create_dir(&menu).unwrap();

    let manager = FakeServiceManager::default();
    let result = set_autostart_enabled(false, &paths(&unit_path, exe), &SHIPPED, &manager);

    assert!(result.is_err());
    assert!(
        manager.executed.borrow().is_empty(),
        "the unit must not be disabled when an entry cannot be handled"
    );
    assert_eq!(std::fs::read_to_string(&desktop).unwrap(), before);
}

#[test]
fn set_autostart_enabled_false_restores_entries_when_disable_fails() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let autostart_dir = temp.path().join("autostart");
    let desktop = autostart_dir.join(&*AUTOSTART_ENTRY);
    let menu = autostart_dir.join(&*MENU_ENTRY);
    std::fs::create_dir_all(unit_path.parent().unwrap()).unwrap();
    let exe = Path::new("/usr/bin/tessera");
    set_autostart_enabled(
        true,
        &paths(&unit_path, exe),
        &SHIPPED,
        &FakeServiceManager::default(),
    )
    .unwrap();
    std::fs::write(&menu, SHIPPED.menu_entry.as_bytes()).unwrap();
    let before = std::fs::read_to_string(&desktop).unwrap();

    let result = set_autostart_enabled(
        false,
        &paths(&unit_path, exe),
        &SHIPPED,
        &FakeServiceManager::new().failing(None, "systemctl failed"),
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read_to_string(&desktop).unwrap(), before);
    assert_eq!(std::fs::read_to_string(&menu).unwrap(), SHIPPED.menu_entry);
}

#[test]
fn set_autostart_enabled_true_restores_menu_copy_when_enable_fails() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let autostart_dir = temp.path().join("autostart");
    let desktop = autostart_dir.join(&*AUTOSTART_ENTRY);
    let menu = autostart_dir.join(&*MENU_ENTRY);
    std::fs::create_dir_all(unit_path.parent().unwrap()).unwrap();
    // An existing unit skips the install step, so only the entry rollback is exercised.
    std::fs::write(&unit_path, "# Existing unit").unwrap();
    std::fs::create_dir_all(&autostart_dir).unwrap();
    std::fs::write(&menu, SHIPPED.menu_entry.as_bytes()).unwrap();
    let exe = Path::new("/usr/bin/tessera");

    let result = set_autostart_enabled(
        true,
        &paths(&unit_path, exe),
        &SHIPPED,
        &FakeServiceManager::new().failing(None, "systemctl failed"),
    );

    assert!(result.is_err());
    assert_eq!(std::fs::read_to_string(&menu).unwrap(), SHIPPED.menu_entry);
    assert!(!desktop.exists());
}

/// Another program writes the entry after Tessera saw none and before it writes its own.
#[test]
fn a_failed_enable_keeps_an_entry_that_appeared_meanwhile() {
    struct EntryAppears<'a>(&'a Path);
    impl ServiceManager for EntryAppears<'_> {
        fn run(&self, _: &[&str]) -> Result<(), ServiceError> {
            Ok(())
        }
        fn query(&self, _: &[&str]) -> Result<String, ServiceError> {
            std::fs::create_dir_all(self.0.parent().unwrap()).unwrap();
            std::fs::write(self.0, "foreign").unwrap();
            Ok("/usr/lib/systemd/user/tessera.service".to_owned())
        }
    }
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = temp.path().join("autostart").join(&*AUTOSTART_ENTRY);

    let result = set_autostart_enabled(
        true,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &EntryAppears(&desktop),
    );

    assert!(result.is_err());
    assert_eq!(
        std::fs::read_to_string(&desktop).unwrap_or_default(),
        "foreign"
    );
}

#[test]
fn set_autostart_enabled_rejects_invalid_unit_name_or_relative_path() {
    let manager = FakeServiceManager::default();
    let exe = Path::new("/usr/bin/tessera");

    let rel_path = Path::new("tessera.service");
    assert!(set_autostart_enabled(true, &paths(rel_path, exe), &SHIPPED, &manager).is_err());

    let wrong_name = Path::new("/etc/systemd/user/other.service");
    assert!(set_autostart_enabled(true, &paths(wrong_name, exe), &SHIPPED, &manager).is_err());
}

#[test]
fn disable_removes_autostart_entry_written_for_a_previous_executable() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = write_autostart_entry(&temp, &managed_autostart_entry("/usr/local/bin/tessera"));
    let manager = FakeServiceManager::default();

    set_autostart_enabled(
        false,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    assert!(
        !desktop.exists(),
        "a Tessera entry left by a previous executable must still be removable"
    );
    assert_eq!(
        *manager.executed.borrow(),
        vec![vec!["disable".to_string(), UNIT.to_string()]]
    );
}

#[test]
fn enable_migrates_autostart_entry_to_the_current_executable() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = write_autostart_entry(&temp, &managed_autostart_entry("/usr/local/bin/tessera"));
    let manager = FakeServiceManager::default();

    set_autostart_enabled(
        true,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    let contents = std::fs::read_to_string(&desktop).unwrap();
    assert!(
        contents
            .lines()
            .any(|line| line == "Exec=\"/usr/bin/tessera\" --autostart"),
        "stale Exec must be migrated to the current executable: {contents}"
    );
    assert!(!contents.contains("/usr/local/bin/tessera"));
    let icon = format!("Icon={}", tessera_ui::APPLICATION_ID);
    assert!(
        contents.lines().any(|line| line == icon.as_str()),
        "identity keys must survive migration: {contents}"
    );
    assert!(
        manager
            .executed
            .borrow()
            .contains(&vec!["enable".to_string(), UNIT.to_string()])
    );
}

#[test]
fn enable_preserves_user_edits_while_migrating_the_autostart_exec_line() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let customized = managed_autostart_entry("/opt/old-tessera/tessera").replace(
        "Name=Tessera\n",
        "Name=Tessera\n# user note: started at login\nX-Tessera-User=keep\n",
    );
    let desktop = write_autostart_entry(&temp, &customized);
    let manager = FakeServiceManager::default();

    set_autostart_enabled(
        true,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    let contents = std::fs::read_to_string(&desktop).unwrap();
    assert!(
        contents
            .lines()
            .any(|line| line == "Exec=\"/usr/bin/tessera\" --autostart"),
        "Exec must be migrated: {contents}"
    );
    assert!(
        contents
            .lines()
            .any(|line| line == "# user note: started at login"),
        "user comments must not be destroyed silently: {contents}"
    );
    assert!(
        contents.lines().any(|line| line == "X-Tessera-User=keep"),
        "user keys must not be destroyed silently: {contents}"
    );
}

#[test]
fn autostart_entry_of_another_application_is_left_alone() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let foreign = managed_autostart_entry("/usr/bin/tessera")
        .replace(&format!("Icon={APPLICATION_ID}"), "Icon=org.example.Other");
    let desktop = write_autostart_entry(&temp, &foreign);
    let manager = FakeServiceManager::default();

    for enabled in [true, false] {
        assert!(
            set_autostart_enabled(
                enabled,
                &paths(&unit, Path::new("/usr/bin/tessera")),
                &SHIPPED,
                &manager
            )
            .is_err(),
            "an entry edited into another application must not be managed (enabled={enabled})"
        );
    }
    assert_eq!(std::fs::read_to_string(&desktop).unwrap(), foreign);
    assert!(manager.executed.borrow().is_empty());
}

#[test]
fn n0_autostart_opt_in_and_out_stay_inside_the_isolated_xdg_directory() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = temp.path().join("autostart").join(&*AUTOSTART_ENTRY);
    let exe = Path::new("/usr/bin/tessera");
    let manager = FakeServiceManager::default();

    set_autostart_enabled(true, &paths(&unit, exe), &SHIPPED, &manager).unwrap();
    assert!(
        desktop.is_file(),
        "opt-in writes under the isolated XDG dir"
    );
    assert!(
        unit.is_file(),
        "the user unit is installed in the isolated dir too"
    );

    set_autostart_enabled(false, &paths(&unit, exe), &SHIPPED, &manager).unwrap();
    assert!(!desktop.exists(), "opt-out removes the isolated entry");

    // Only systemd --user calls were requested, all through the mock: install, enable, disable.
    let executed = manager.executed.borrow();
    assert!(executed.iter().any(|call| call == &["enable", UNIT]));
    assert!(executed.iter().any(|call| call == &["disable", UNIT]));
}

#[test]
fn a_blocked_entry_slot_fails_the_opt_in_and_leaves_the_session_operable() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let desktop = temp.path().join("autostart").join(&*AUTOSTART_ENTRY);
    let exe = Path::new("/usr/bin/tessera");
    let manager = FakeServiceManager::default();

    // An entry slot that is not a regular file makes opt-in fail without a permission prompt.
    std::fs::create_dir_all(&desktop).unwrap();
    assert!(set_autostart_enabled(true, &paths(&unit, exe), &SHIPPED, &manager).is_err());
    assert!(
        manager.executed.borrow().is_empty(),
        "nothing ran after the blocked opt-in"
    );

    // Once the slot is clear, opt-in and opt-out succeed.
    std::fs::remove_dir_all(&desktop).unwrap();
    set_autostart_enabled(true, &paths(&unit, exe), &SHIPPED, &manager).unwrap();
    assert!(desktop.is_file());
    set_autostart_enabled(false, &paths(&unit, exe), &SHIPPED, &manager).unwrap();
    assert!(!desktop.exists());
}

/// A manager that accepts `enable`/`disable` and applies neither: the request
/// is delivered, the state is not. The provider must observe that and refuse
/// to report the change as applied.
#[test]
fn enabling_is_refused_when_systemd_still_reports_the_unit_disabled() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::with_enabled(false).ignoring_changes();
    let provider = provider(&unit, Path::new("/usr/bin/tessera"), &manager);

    let error = provider.try_enable().unwrap_err();

    assert!(
        matches!(error, AutostartError::VerificationFailed(_)),
        "{error:?}"
    );
    assert!(
        manager
            .executed
            .borrow()
            .contains(&vec!["enable".to_owned(), UNIT.to_owned()])
    );
}

#[test]
fn disabling_is_refused_when_systemd_still_reports_the_unit_enabled() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::with_enabled(true).ignoring_changes();
    let provider = provider(&unit, Path::new("/usr/bin/tessera"), &manager);

    let error = provider.try_disable().unwrap_err();

    assert!(
        matches!(error, AutostartError::VerificationFailed(_)),
        "{error:?}"
    );
}

#[test]
fn a_toggle_the_manager_ignores_is_not_reported_as_applied() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::with_enabled(false).ignoring_changes();

    let result = toggle_autostart_with(&unit, Path::new("/usr/bin/tessera"), &manager);

    assert!(matches!(result, Err(AutostartError::VerificationFailed(_))));
}

#[test]
fn the_readback_that_cannot_be_read_is_an_error_not_a_confirmation() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    // `is-enabled` answers a state systemd does not define: nothing was observed.
    let manager = FakeServiceManager::new().answering("is-enabled", "bogus");
    let provider = provider(&unit, Path::new("/usr/bin/tessera"), &manager);

    assert!(matches!(
        provider.try_enable(),
        Err(AutostartError::IoFailure(_))
    ));
}

/// The failure detail is the caller's wording of the inner error, never a raw message id.
#[test]
fn an_autostart_io_failure_detail_never_leaks_a_message_id() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::new().answering("is-enabled", "bogus");
    let provider = provider(&unit, Path::new("/usr/bin/tessera"), &manager);

    let Err(AutostartError::IoFailure(enabling)) = provider.try_enable() else {
        panic!("the readback must fail");
    };
    let AutostartState::Unavailable {
        reason: AutostartError::IoFailure(state),
    } = provider.state()
    else {
        panic!("the state must be unavailable");
    };

    for detail in [enabling, state] {
        assert!(!detail.contains("error-service"), "{detail}");
    }
}

#[test]
fn the_installed_autostart_entry_is_the_shipped_entry_the_constant_names() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::new();

    set_autostart_enabled(
        true,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    // The installed file carries the name the shipped entry gives.
    let installed = temp.path().join("autostart").join(&*AUTOSTART_ENTRY);
    assert!(installed.is_file(), "missing installed entry");
    assert_eq!(
        installed.file_name().and_then(|name| name.to_str()),
        Some(SHIPPED.autostart_entry_name.as_ref())
    );

    // Its content is the shipped entry with the Exec line rewritten.
    let contents = std::fs::read_to_string(&installed).unwrap();
    assert!(SHIPPED.autostart_entry.contains("Exec=tessera --autostart"));
    assert!(contents.contains("Exec=\"/usr/bin/tessera\" --autostart"));
    assert_eq!(
        contents.replace(
            "Exec=\"/usr/bin/tessera\" --autostart",
            "Exec=tessera --autostart"
        ),
        SHIPPED.autostart_entry
    );
}

#[test]
fn disabling_autostart_removes_the_menu_entry_copy_from_the_autostart_directory() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let autostart = temp.path().join("autostart");
    std::fs::create_dir_all(&autostart).unwrap();

    // The user copied the application-menu entry into the autostart directory:
    // the session would start Tessera in preferences mode at every login.
    let menu = autostart.join(&*MENU_ENTRY);
    std::fs::write(&menu, SHIPPED.menu_entry.as_bytes()).unwrap();

    let manager = FakeServiceManager::new();
    set_autostart_enabled(
        false,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    assert!(
        !menu.exists(),
        "the menu entry copy must not keep Tessera starting at login"
    );
}

#[test]
fn enabling_autostart_leaves_one_tessera_entry_in_the_autostart_directory() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let autostart = temp.path().join("autostart");
    std::fs::create_dir_all(&autostart).unwrap();

    let menu = autostart.join(&*MENU_ENTRY);
    std::fs::write(&menu, SHIPPED.menu_entry.as_bytes()).unwrap();

    let manager = FakeServiceManager::new();
    set_autostart_enabled(
        true,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    assert!(!menu.exists());
    assert!(autostart.join(&*AUTOSTART_ENTRY).is_file());
}

#[test]
fn an_edited_menu_entry_copy_belongs_to_the_user_and_is_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user/tessera.service");
    let autostart = temp.path().join("autostart");
    std::fs::create_dir_all(&autostart).unwrap();

    let menu = autostart.join(&*MENU_ENTRY);
    std::fs::write(
        &menu,
        "[Desktop Entry]\nType=Application\nName=Tessera\nExec=tessera --preferences\n",
    )
    .unwrap();

    let manager = FakeServiceManager::new();
    set_autostart_enabled(
        false,
        &paths(&unit, Path::new("/usr/bin/tessera")),
        &SHIPPED,
        &manager,
    )
    .unwrap();

    assert!(menu.exists(), "an edited entry must not be removed");
}

#[test]
fn xdg_systemd_autostart_conforms() {
    let temp = tempfile::tempdir().unwrap();
    let unit = temp.path().join("systemd/user").join(UNIT);
    let manager = FakeServiceManager::with_enabled(false).installed();
    let provider = provider(&unit, Path::new("/usr/bin/tessera"), &manager);
    tessera_ui_test_support::conformance::autostart_round_trip(&provider);
}

#[test]
fn installed_service_assets_resolve_through_the_bundled_data_dir() {
    // A staged data directory with marked templates: everything the service
    // command installs has to come from these files, not from the copies
    // compiled into the binary.
    let temp = tempfile::tempdir().unwrap();
    let data_dir = temp.path().join("share/tessera");
    std::fs::create_dir_all(&data_dir).unwrap();
    let staged_autostart = format!(
        "[Desktop Entry]\nType=Application\nName={APP_NAME}\nIcon={APPLICATION_ID}\nExec={CONTROLLER_PROGRAM} {AUTOSTART_ARG}\n# X-Tessera-Staged=autostart\n"
    );
    std::fs::write(data_dir.join(&*AUTOSTART_ENTRY), staged_autostart).unwrap();
    let staged_unit = format!(
        "[Unit]\nDescription={APP_NAME}\n# X-Tessera-Staged=unit\n\n[Service]\nExecStart=/usr/bin/{CONTROLLER_PROGRAM} {AUTOSTART_ARG}\n\n[Install]\nWantedBy=graphical-session.target\n"
    );
    std::fs::write(data_dir.join(UNIT), staged_unit).unwrap();

    let unit_path = temp.path().join("config/systemd/user/tessera.service");
    let executable = Path::new("/opt/tessera/bin/tessera");
    set_autostart_enabled(
        true,
        &AutostartPaths {
            data_dir: data_dir.to_path_buf(),
            ..paths(&unit_path, executable)
        },
        &SHIPPED,
        &FakeServiceManager::new(),
    )
    .unwrap();

    let autostart =
        std::fs::read_to_string(temp.path().join("config/autostart").join(&*AUTOSTART_ENTRY))
            .expect("the autostart entry is installed");
    assert!(
        autostart.contains("# X-Tessera-Staged=autostart"),
        "the autostart entry comes from the data directory: {autostart}"
    );
    assert!(
        autostart.contains("Exec=\"/opt/tessera/bin/tessera\" --autostart"),
        "the installed entry still launches the running executable: {autostart}"
    );

    let unit = std::fs::read_to_string(&unit_path).expect("the user unit is installed");
    assert!(
        unit.contains("# X-Tessera-Staged=unit"),
        "the user unit comes from the data directory: {unit}"
    );
    assert!(
        unit.contains("ExecStart=\"/opt/tessera/bin/tessera\" --autostart"),
        "the installed unit still launches the running executable: {unit}"
    );
}

#[test]
fn the_unit_the_package_installed_beside_the_executable_is_what_service_install_writes() {
    // No package installs `<prefix>/share/tessera`; the unit lives in
    // `<prefix>/lib/systemd/user`, so a distribution's edit of it must reach
    // `~/.config/systemd/user` rather than the copy compiled into the binary.
    let temp = tempfile::tempdir().unwrap();
    let unit_dir = temp.path().join("prefix/lib/systemd/user");
    std::fs::create_dir_all(&unit_dir).unwrap();
    std::fs::write(
        unit_dir.join(UNIT),
        "[Unit]\nDescription=Tessera\n# X-Tessera-Packaged=unit\n\n[Service]\nExecStart=/usr/bin/tessera --autostart\n\n[Install]\nWantedBy=graphical-session.target\n",
    )
    .unwrap();
    let empty_data_dir = temp.path().join("no-share-tessera");
    let unit_path = temp.path().join("config/systemd/user/tessera.service");
    let executable = temp.path().join("prefix/bin/tessera");

    set_autostart_enabled(
        true,
        &AutostartPaths {
            data_dir: empty_data_dir.to_path_buf(),
            ..paths(&unit_path, &executable)
        },
        &SHIPPED,
        &FakeServiceManager::new(),
    )
    .unwrap();

    let unit = std::fs::read_to_string(&unit_path).expect("the user unit is installed");
    assert!(
        unit.contains("# X-Tessera-Packaged=unit"),
        "the user unit comes from the packaged copy: {unit}"
    );
    assert!(
        unit.contains(&format!(
            "ExecStart=\"{}\" --autostart",
            executable.display()
        )),
        "the installed unit still launches the running executable: {unit}"
    );
}

#[test]
fn is_autostart_enabled_treats_systemd_states_correctly() {
    let check = |state: &str| {
        let manager = FakeServiceManager::with_query(Ok(state.to_string()));
        is_autostart_enabled_with(&manager)
    };

    assert!(check("enabled").unwrap());
    assert!(check("enabled\n").unwrap());
    assert!(check("enabled-runtime").unwrap());

    for state in [
        "disabled",
        "disabled\n",
        "masked",
        "masked-runtime",
        "static",
        "not-found",
        "alias",
        "indirect",
        "generated",
        "transient",
    ] {
        assert!(!check(state).unwrap(), "state: {state}");
    }

    assert_eq!(
        check("unexpected-state-code\n"),
        Err(ServiceError::UnitState("unexpected-state-code".into()))
    );
}

#[test]
fn is_autostart_enabled_propagates_connection_errors() {
    let err_manager = FakeServiceManager::with_query(Err(ServiceError::Detail(
        "Failed to connect to bus".into(),
    )));
    assert!(is_autostart_enabled_with(&err_manager).is_err());
}

#[test]
fn execute_forwards_every_command_systemctl_takes_verbatim() {
    let temp = tempfile::tempdir().unwrap();
    let unit_path = temp.path().join("systemd/user/tessera.service");
    let manager = FakeServiceManager::default();
    let exe = Path::new("/usr/bin/tessera");

    for cmd in [
        ServiceVerb::Start,
        ServiceVerb::Stop,
        ServiceVerb::Enable,
        ServiceVerb::Disable,
        ServiceVerb::Reload,
        ServiceVerb::Restart,
    ] {
        execute(cmd, &paths(&unit_path, exe), &SHIPPED, &manager).unwrap();
    }

    assert_eq!(
        *manager.executed.borrow(),
        vec![
            vec!["start".to_string(), UNIT.to_string()],
            vec!["stop".to_string(), UNIT.to_string()],
            vec!["enable".to_string(), UNIT.to_string()],
            vec!["disable".to_string(), UNIT.to_string()],
            vec!["reload".to_string(), UNIT.to_string()],
            vec!["restart".to_string(), UNIT.to_string()],
        ]
    );
}

mod hidden_entry {
    use std::path::PathBuf;
    use std::sync::Arc;

    use tessera_ui_platform_freedesktop::DesktopEntry;
    use tessera_ui_platform_freedesktop::autostart::{
        XdgSystemdAutostart, is_managed_autostart_entry,
    };

    use super::*;

    const EXE: &str = "/usr/bin/tessera";

    fn paths_with(unit: &Path, system_config_dirs: Vec<PathBuf>) -> AutostartPaths {
        AutostartPaths {
            system_config_dirs,
            ..paths(unit, Path::new(EXE))
        }
    }

    /// A config directory with the unit path and the user entry path.
    fn config() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let config = tempfile::tempdir().unwrap();
        let unit = config.path().join("systemd/user").join(UNIT);
        let entry = config.path().join("autostart").join(&*AUTOSTART_ENTRY);
        (config, unit, entry)
    }

    fn hidden(entry: &str) -> String {
        let hidden = entry.replacen("[Desktop Entry]\n", "[Desktop Entry]\nHidden=true\n", 1);
        assert_ne!(hidden, entry, "the fixture needs a main group header");
        hidden
    }

    #[test]
    fn disabling_hides_a_system_wide_entry_with_a_user_override() {
        let (_config, unit, entry) = config();
        let system = tempfile::tempdir().unwrap();
        let system_entry = system.path().join("autostart").join(&*AUTOSTART_ENTRY);
        std::fs::create_dir_all(system_entry.parent().unwrap()).unwrap();
        std::fs::write(&system_entry, managed_autostart_entry(EXE)).unwrap();

        set_autostart_enabled(
            false,
            &paths_with(&unit, vec![system.path().to_owned()]),
            &SHIPPED,
            &FakeServiceManager::new().answering("is-enabled", "disabled"),
        )
        .unwrap();

        let contents = std::fs::read_to_string(&entry).expect("a user override must exist");
        assert!(!DesktopEntry::parse(&contents).unwrap().autostart_enabled());
        assert!(
            is_managed_autostart_entry(&contents),
            "a later toggle must still recognise the override as Tessera's"
        );
    }

    #[test]
    fn enabling_clears_the_hidden_key_a_user_left_in_the_entry() {
        let (_config, unit, entry) = config();
        std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
        std::fs::write(&entry, hidden(&managed_autostart_entry(EXE))).unwrap();

        set_autostart_enabled(
            true,
            &paths_with(&unit, Vec::new()),
            &SHIPPED,
            &FakeServiceManager::new().answering("is-enabled", "enabled"),
        )
        .unwrap();

        let contents = std::fs::read_to_string(&entry).unwrap();
        assert!(DesktopEntry::parse(&contents).unwrap().autostart_enabled());
    }

    #[test]
    fn the_state_is_disabled_while_the_entry_is_hidden() {
        let (_config, unit, entry) = config();
        let provider = XdgSystemdAutostart::new(
            paths_with(&unit, Vec::new()),
            (*SHIPPED).clone(),
            FakeServiceManager::new().answering("is-enabled", "enabled"),
            Arc::new(|error| error.to_string()),
        );
        assert_eq!(provider.state(), AutostartState::Enabled);

        std::fs::create_dir_all(entry.parent().unwrap()).unwrap();
        std::fs::write(&entry, hidden(&managed_autostart_entry(EXE))).unwrap();

        assert_eq!(provider.state(), AutostartState::Disabled);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// A Shell that accepts every step, started long ago, with the extension on GNOME's list.
#[derive(Default)]
struct Shell {
    known: bool,
    all_off: bool,
    list_reads: Arc<AtomicU32>,
}

impl ShellControl for Shell {
    fn known(&self) -> bool {
        self.known
    }
    fn started(&self) -> Option<SystemTime> {
        Some(SystemTime::UNIX_EPOCH)
    }
    fn turned_on(&self) -> bool {
        self.list_reads.fetch_add(1, Ordering::SeqCst);
        true
    }
    fn all_off(&self) -> bool {
        self.all_off
    }
    fn enable(&self) -> Result<(), ShellError> {
        Ok(())
    }
    fn disable(&self) -> Result<(), ShellError> {
        Ok(())
    }
    fn forget_disabled(&self) -> Result<(), ShellError> {
        Ok(())
    }
}

#[test]
fn gsettings_lists_round_trip() {
    assert_eq!(parse_string_list("@as []"), Some(vec![]));
    assert_eq!(parse_string_list("[]"), Some(vec![]));
    assert_eq!(
        parse_string_list("['a@b', 'c']"),
        Some(vec!["a@b".to_owned(), "c".to_owned()])
    );
    assert_eq!(parse_string_list("['a' 'b']"), None);
    assert_eq!(parse_string_list("nonsense"), None);
    assert_eq!(format_string_list(&[]), "@as []");
    assert_eq!(
        format_string_list(&["a".to_owned(), "b".to_owned()]),
        "['a', 'b']"
    );
}

#[test]
fn extension_membership_preserves_siblings_and_deduplicates() {
    let siblings = vec!["first".to_owned(), "last".to_owned()];
    let mut enabled = siblings.clone();
    let mut disabled = membership(siblings.clone(), true);
    for _ in 0..2 {
        enable_at_login(|key, add| {
            let list = match key {
                "enabled-extensions" => &mut enabled,
                "disabled-extensions" => &mut disabled,
                _ => panic!("unexpected key {key}"),
            };
            *list = membership(std::mem::take(list), add);
            Ok(())
        })
        .unwrap();
    }
    assert_eq!(disabled, siblings);
    assert_eq!(enabled, membership(siblings.clone(), true));
    assert_eq!(membership(enabled, false), siblings);
    assert_eq!(membership(disabled, false), siblings);
}

#[test]
fn forgetting_tessera_keeps_every_other_disabled_extension_in_order() {
    let list = ["a@x", EXTENSION_UUID, "b@y"].map(str::to_owned).to_vec();
    assert_eq!(without_uuid(list), ["a@x", "b@y"]);
    assert_eq!(
        without_uuid(vec![EXTENSION_UUID.to_owned()]),
        Vec::<String>::new()
    );
}

/// A dconf list the Shell writes into after `reads_before_write` reads, as its async commit does.
fn forget_against(
    shell_knows: bool,
    reads_before_write: u32,
    keeps_writes: bool,
) -> (Result<(), ShellError>, Vec<String>, u32) {
    use std::cell::{Cell, RefCell};
    let store = RefCell::new(vec!["a@x".to_owned()]);
    let reads = Cell::new(0_u32);
    let writes = Cell::new(0_u32);
    let result = forget_settled(
        shell_knows,
        &mut || {
            reads.set(reads.get() + 1);
            if reads.get() == reads_before_write {
                store.borrow_mut().push(EXTENSION_UUID.to_owned());
            }
            Ok(store.borrow().clone())
        },
        &mut |list| {
            writes.set(writes.get() + 1);
            if keeps_writes {
                *store.borrow_mut() = list.to_vec();
            }
            Ok(())
        },
        &mut || {},
    );
    (result, store.into_inner(), writes.get())
}

#[test]
fn forgetting_waits_for_the_shells_late_write_instead_of_missing_it() {
    let (result, store, writes) = forget_against(true, 4, true);
    result.unwrap();
    assert_eq!(store, ["a@x"]);
    assert_eq!(writes, 1);
}

#[test]
fn a_shell_that_does_not_know_the_extension_is_not_waited_for() {
    let (result, store, writes) = forget_against(false, 4, true);
    result.unwrap();
    assert_eq!(store, ["a@x"]);
    assert_eq!(writes, 0);
}

#[test]
fn a_uuid_that_will_not_go_away_is_reported() {
    let (result, _, _) = forget_against(true, 1, false);
    assert_eq!(
        result.unwrap_err(),
        ShellError::NotSettled {
            uuid: EXTENSION_UUID,
            attempts: tessera_backend::integration::REMOVAL_SETTLE_POLLS
        }
    );
}

#[test]
fn install_writes_every_shipped_file_and_reads_back_as_current() {
    let home = tempfile::tempdir().unwrap();
    install_files_with_home(home.path(), home.path()).unwrap();
    for file in &SHIPPED_EXTENSION_FILES {
        assert_eq!(
            std::fs::read(extension_dir(home.path()).join(file.name)).unwrap(),
            file.bytes,
            "{}",
            file.name
        );
    }
    assert_eq!(
        inspect_with_home(home.path(), home.path()),
        Installed::Current
    );
}

/// A module the entry point imports counts like the entry point: a stale or missing one is drift.
#[test]
fn a_changed_or_missing_module_is_drift() {
    let home = tempfile::tempdir().unwrap();
    let modules = SHIPPED_EXTENSION_FILES
        .iter()
        .filter(|file| file.name != EXTENSION_FILE);
    for file in modules {
        install_files_with_home(home.path(), home.path()).unwrap();
        let path = extension_dir(home.path()).join(file.name);
        std::fs::write(&path, b"// edited").unwrap();
        assert_eq!(
            inspect_with_home(home.path(), home.path()),
            Installed::Drifted,
            "{}",
            file.name
        );
        std::fs::remove_file(&path).unwrap();
        assert_eq!(
            inspect_with_home(home.path(), home.path()),
            Installed::Drifted,
            "{}",
            file.name
        );
    }
}

#[test]
fn integration_activation_follows_shell_knowledge_and_file_changes() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let install = |known| {
        let shell = Shell {
            known,
            ..Shell::default()
        };
        install_with_home(home, home, &shell).unwrap()
    };
    assert_eq!(install(true), InstallReport::NextLogin);
    assert_eq!(install(false), InstallReport::NextLogin);
    assert_eq!(install(true), InstallReport::Enabled);
    std::fs::write(installed_script(home), b"old").unwrap();
    assert_eq!(install(true), InstallReport::NextLogin);
}

/// Turning an extension on again does not make it newer than the session that loaded it. Files that
/// came back with an old time are unknown to the Shell and are new to it.
#[test]
fn turning_on_current_files_keeps_their_time_when_the_shell_knows_them() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    install_files_with_home(home, home).unwrap();
    let script = std::fs::File::open(installed_script(home)).unwrap();
    script.set_modified(SystemTime::UNIX_EPOCH).unwrap();
    let is_old_after_turning_on = |known| {
        let shell = Shell {
            known,
            ..Shell::default()
        };
        install_with_home(home, home, &shell).unwrap();
        let script = std::fs::metadata(installed_script(home)).unwrap();
        script.modified().unwrap() == SystemTime::UNIX_EPOCH
    };
    assert!(is_old_after_turning_on(true));
    assert!(!is_old_after_turning_on(false));
}

/// The tray looks at every tick, and one read of GNOME's settings starts three processes.
#[test]
fn the_settings_of_gnome_are_read_again_only_after_a_change_or_a_while() {
    let home = tempfile::tempdir().unwrap();
    let list_reads = Arc::new(AtomicU32::new(0));
    let extension = GnomeExtension::new(
        home.path().to_owned(),
        home.path().to_owned(),
        Box::new(Shell {
            list_reads: list_reads.clone(),
            ..Shell::default()
        }),
    );
    for reads in [1, 2] {
        extension.install().unwrap();
        for _ in 0..3 {
            assert!(extension.awaits_login());
        }
        assert_eq!(list_reads.load(Ordering::SeqCst), reads);
    }
}

#[test]
fn the_main_switch_and_the_disabled_list_win_over_the_enabled_list() {
    let ours = format!("['a@x', '{EXTENSION_UUID}']");
    let read = |all_off, disabled, enabled| {
        move |key: &str| {
            let value: Option<&str> = match key {
                "disable-user-extensions" => all_off,
                "disabled-extensions" => disabled,
                "enabled-extensions" => enabled,
                _ => panic!("unexpected key {key}"),
            };
            value.map(str::to_owned)
        }
    };
    let (none, ours) = (Some("@as []"), Some(ours.as_str()));
    let (on, off) = (Some("false"), Some("true"));
    assert!(turned_on_by(read(on, none, ours)));
    assert!(!turned_on_by(read(off, none, ours)), "all are off");
    assert!(!turned_on_by(read(on, ours, ours)), "disabled wins");
    assert!(!turned_on_by(read(on, none, none)));
    for unread in [(None, none, ours), (on, None, ours), (on, none, None)] {
        assert!(!turned_on_by(read(unread.0, unread.1, unread.2)));
    }
}

/// Neither the running Shell nor the next login runs the extension then.
#[test]
fn an_install_says_that_all_extensions_are_off() {
    for known in [true, false] {
        let home = tempfile::tempdir().unwrap();
        let shell = Shell {
            known,
            all_off: true,
            ..Shell::default()
        };
        for _ in 0..2 {
            let report = install_with_home(home.path(), home.path(), &shell).unwrap();
            assert_eq!(report, InstallReport::AllOff);
        }
    }
}

#[test]
fn the_shell_started_when_its_socket_was_made() {
    let runtime = tempfile::tempdir().unwrap();
    let path = runtime.path().join("wayland-0");
    let read = |display: &str| socket_time(runtime.path(), Path::new(display));
    assert_eq!(read("wayland-0"), None);
    let _socket = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let made = std::fs::symlink_metadata(&path).unwrap().modified().ok();
    assert!(made.is_some());
    assert_eq!(read("wayland-0"), made);
    // The display can be a whole path.
    assert_eq!(read(path.to_str().unwrap()), made);
}

/// "The files that were there before are whole."
#[test]
fn an_update_that_fails_leaves_the_files_that_were_there_whole() {
    let data = tempfile::tempdir().unwrap();
    let home = tempfile::tempdir().unwrap();
    let dir = extension_dir(data.path());
    std::fs::create_dir_all(&dir).unwrap();
    let (last, before) = SHIPPED_EXTENSION_FILES.split_last().unwrap();
    for file in before {
        std::fs::write(dir.join(file.name), b"old").unwrap();
    }
    // A file cannot take the place of the directory that has the name of the last one.
    std::fs::create_dir_all(dir.join(last.name).join("blocked")).unwrap();
    let whole = || {
        before
            .iter()
            .all(|file| std::fs::read(dir.join(file.name)).unwrap() == b"old")
    };

    // Nothing can be made or moved beside the earlier copy.
    let extensions = dir.parent().unwrap();
    let mode = |mode| {
        std::fs::set_permissions(extensions, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    // The RPM build runs this as root, and root writes into any folder.
    if !rustix::process::geteuid().is_root() {
        mode(0o555);
        let refused = install_files_with_home(data.path(), home.path());
        mode(0o755);
        assert!(refused.is_err());
        assert!(whole(), "new files among old ones");
    }

    install_files_with_home(data.path(), home.path()).unwrap();
    assert_eq!(
        inspect_with_home(data.path(), home.path()),
        Installed::Current
    );
    // Nothing but the extension stays.
    let left = std::fs::read_dir(extensions).unwrap();
    assert_eq!(left.count(), 1);
}

/// The folder of the extensions can be a link to another file system, where a rename from
/// outside fails.
#[cfg(target_os = "linux")]
#[test]
fn an_extensions_folder_on_another_file_system_takes_the_update() {
    let data = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir_in("/dev/shm").unwrap();
    std::fs::create_dir_all(data.path().join("gnome-shell")).unwrap();
    std::os::unix::fs::symlink(other.path(), data.path().join("gnome-shell/extensions")).unwrap();
    for _ in 0..2 {
        install_files_with_home(data.path(), data.path()).unwrap();
    }
    assert_eq!(
        inspect_with_home(data.path(), data.path()),
        Installed::Current
    );
}

/// The files a link leads to are not the ones of Tessera.
#[test]
fn a_link_in_the_place_of_the_extension_is_replaced_and_not_followed() {
    let data = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    std::fs::write(other.path().join(EXTENSION_FILE), b"mine").unwrap();
    let dir = extension_dir(data.path());
    std::fs::create_dir_all(dir.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(other.path(), &dir).unwrap();
    install_files_with_home(data.path(), data.path()).unwrap();
    assert!(!dir.is_symlink());
    assert_eq!(
        std::fs::read(other.path().join(EXTENSION_FILE)).unwrap(),
        b"mine"
    );
}

/// No extension was there, so a failed install leaves none.
#[test]
fn a_first_install_that_fails_leaves_no_extension() {
    let data = tempfile::tempdir().unwrap();
    // The folder of the extension cannot be made: a file has the name of its parent.
    std::fs::create_dir_all(data.path().join("gnome-shell")).unwrap();
    std::fs::write(data.path().join("gnome-shell/extensions"), b"").unwrap();
    assert!(install_files_with_home(data.path(), data.path()).is_err());
    assert!(!extension_dir(data.path()).exists());
}

/// Every other entry comes back as it was, also one that `gsettings` prints in double quotes.
#[test]
fn a_name_with_a_quote_survives_the_list() {
    let printed = "[\"it's@example.org\", 'a@example.org']";
    let list = parse_string_list(printed).unwrap();
    let written = format_string_list(&membership(list.clone(), true));
    let again = parse_string_list(&written).map(without_uuid);
    assert_eq!(again, Some(list), "written: {written}");
}

/// `gsettings` prints a backslash as two, and a list Tessera cannot read stays an error.
#[test]
fn escapes_are_read_and_written_as_gvariant_does() {
    assert_eq!(
        parse_string_list(r#"['a\\b', 'it\'s "x"', 'tab\tend', '\u00e9']"#),
        Some(
            ["a\\b", "it's \"x\"", "tab\tend", "\u{e9}"]
                .map(str::to_owned)
                .to_vec()
        )
    );
    assert_eq!(
        format_string_list(&["a\\b".to_owned(), "it's".to_owned()]),
        r"['a\\b', 'it\'s']"
    );
    assert_eq!(parse_string_list(r"['a\qb']"), None);
    assert_eq!(parse_string_list(r"['a\'"), None);
}

#[test]
fn turning_on_again_keeps_local_extension_entries() {
    let data = tempfile::tempdir().unwrap();
    let dir = extension_dir(data.path());
    let install = || install_files_with_home(data.path(), data.path()).unwrap();
    install();
    std::fs::write(dir.join("notes"), b"mine").unwrap();
    std::fs::create_dir(dir.join("local")).unwrap();
    std::os::unix::fs::symlink("../notes", dir.join("local/link")).unwrap();
    std::fs::write(dir.join(EXTENSION_FILE), b"old").unwrap();
    install();
    assert_eq!(
        std::fs::read(dir.join("notes")).as_deref().ok(),
        Some(b"mine".as_slice())
    );
    assert_eq!(
        std::fs::read_link(dir.join("local/link")).unwrap(),
        Path::new("../notes")
    );
    assert_eq!(
        inspect_with_home(data.path(), data.path()),
        Installed::Current
    );
}

#[test]
fn removing_the_extension_keeps_local_entries() {
    let data = tempfile::tempdir().unwrap();
    let dir = extension_dir(data.path());
    install_files_with_home(data.path(), data.path()).unwrap();
    std::fs::write(dir.join("notes"), b"mine").unwrap();
    std::fs::create_dir(dir.join("local")).unwrap();
    remove_files(data.path()).unwrap();
    let mut left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    left.sort();
    assert_eq!(left, ["local", "notes"]);
    assert_eq!(std::fs::read(dir.join("notes")).unwrap(), b"mine");
    // Without its own files the folder is no extension: the page offers to install it again.
    assert_eq!(
        inspect_with_home(data.path(), data.path()),
        Installed::Absent
    );
}

#[test]
fn removing_a_linked_extension_leaves_the_files_behind_the_link() {
    let data = tempfile::tempdir().unwrap();
    let elsewhere = tempfile::tempdir().unwrap();
    install_files_with_home(data.path(), data.path()).unwrap();
    let dir = extension_dir(data.path());
    remove_files(data.path()).unwrap();
    assert!(!dir.exists());
    std::fs::write(elsewhere.path().join(EXTENSION_FILE), b"source").unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), &dir).unwrap();
    remove_files(data.path()).unwrap();
    assert!(!dir.is_symlink());
    assert_eq!(
        std::fs::read(elsewhere.path().join(EXTENSION_FILE)).unwrap(),
        b"source"
    );
    remove_files(data.path()).expect("an absent extension is already removed");
}

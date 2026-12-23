// SPDX-License-Identifier: Elastic-2.0
//! Files of other computers with a name that Windows cannot hold: everything else is synced, and the
//! file stays where it is.
use super::*;
use tessera_app_test_support::assert_eq;

#[cfg(unix)]
mod beside_linux {
    use super::*;
    use crate::session::WINDOWS_NAMES;
    use tessera_app_test_support::assert_eq;

    const TEXT: &str = "export default 'theirs';";
    const PLAIN: &str = "layouts/plain.js";

    /// Runs `open` as on a computer that holds only the file names of Windows.
    fn with_windows_names<T>(open: impl FnOnce() -> T) -> T {
        WINDOWS_NAMES.set(true);
        let opened = open();
        WINDOWS_NAMES.set(false);
        opened
    }

    fn page_names(machine: &Machine, name: &str) -> bool {
        machine.page_error().is_some_and(|error| {
            error.starts_with("Windows does not allow this file name") && error.ends_with(name)
        })
    }

    #[rstest::rstest]
    #[case::stream("layouts/a:b.js")]
    #[case::drive("layouts/C:plain.js")]
    #[case::device("layouts/con.js")]
    #[case::session("sessions/nul.json")]
    fn a_file_that_windows_cannot_hold_stops_nothing_and_is_lost_nowhere(#[case] refused: &str) {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Machine::new(dir.path(), "desk", "");
        let mut laptop = with_windows_names(|| Machine::new(dir.path(), "laptop", ""));
        desk.tick();
        laptop.tick();
        let text = if refused.starts_with("sessions/") {
            session("nul", 1)
        } else {
            TEXT.to_owned()
        };
        desk.write(refused, &text);
        desk.write(PLAIN, TEXT);
        desk.edit("window-margin-size: 13\n");
        rounds(&mut [&mut laptop, &mut desk]);
        assert!(laptop.config_text().contains("window-margin-size: 13"));
        assert_eq!(laptop.text(PLAIN).as_deref(), Some(TEXT));
        assert_eq!(laptop.text(refused), None);
        assert!(page_names(&laptop, refused), "{:?}", laptop.page_error());
        assert_eq!(laptop.app.sync_report()["waiting"], serde_json::json!([]));
        with_windows_names(|| restart(&mut laptop));
        laptop.after(60);
        assert!(page_names(&laptop, refused), "{:?}", laptop.page_error());

        laptop.edit("window-margin-size: 17\n");
        std::fs::remove_file(laptop.file(PLAIN)).unwrap();
        laptop.write("layouts/new.js", TEXT);
        rounds(&mut [&mut laptop, &mut desk]);
        assert!(desk.config_text().contains("window-margin-size: 17"));
        assert_eq!(desk.text("layouts/new.js").as_deref(), Some(TEXT));
        assert_eq!(desk.text(refused).as_deref(), Some(text.as_str()));
        assert_eq!(desk.page_error(), None);

        let mut third = Machine::new(dir.path(), "third", "");
        rounds(&mut [&mut third, &mut laptop, &mut desk]);
        assert_eq!(third.text(refused).as_deref(), Some(text.as_str()));
        for machine in [&desk, &laptop, &third] {
            assert_eq!(machine.conflicts(), serde_json::json!([]));
        }
        let settled = published(dir.path());
        rounds(&mut [&mut laptop, &mut desk, &mut third]);
        assert_eq!(published(dir.path()), settled);
    }

    /// Its removal and a new name are edits like any other one.
    #[rstest::rstest]
    fn a_new_name_brings_the_script(#[values(false, true)] removed: bool) {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Machine::new(dir.path(), "desk", "");
        let mut laptop = with_windows_names(|| Machine::new(dir.path(), "laptop", ""));
        let (old, new) = ("layouts/what?.js", "layouts/what.js");
        desk.write(old, TEXT);
        desk.write(PLAIN, TEXT);
        rounds(&mut [&mut desk, &mut laptop]);
        assert!(page_names(&laptop, old), "{:?}", laptop.page_error());
        if removed {
            std::fs::remove_file(desk.file(old)).unwrap();
        } else {
            std::fs::rename(desk.file(old), desk.file(new)).unwrap();
        }
        rounds(&mut [&mut desk, &mut laptop]);
        assert_eq!(laptop.page_error(), None);
        assert_eq!(laptop.text(new).is_some(), !removed);
        assert_eq!(laptop.text(PLAIN).as_deref(), Some(TEXT));
        assert_eq!(desk.text(old), None);
    }

    /// An earlier version recorded the script on the computer that cannot hold it. That it is not
    /// there is no removal.
    #[test]
    fn a_record_of_a_refused_name_removes_the_script_nowhere() {
        let dir = tempfile::tempdir().unwrap();
        let (mut desk, mut laptop) = pair(dir.path());
        let refused = "layouts/a:b.js";
        desk.write(refused, TEXT);
        desk.write(PLAIN, TEXT);
        rounds(&mut [&mut desk, &mut laptop]);
        std::fs::remove_file(laptop.file(refused)).unwrap();
        with_windows_names(|| restart(&mut laptop));
        rounds(&mut [&mut laptop, &mut desk]);
        assert_eq!(desk.text(refused).as_deref(), Some(TEXT));
        assert_eq!(desk.text(PLAIN).as_deref(), Some(TEXT));
        for machine in [&desk, &laptop] {
            assert_eq!(machine.conflicts(), serde_json::json!([]));
        }
        let own: Manifest =
            serde_json::from_slice(&std::fs::read(snapshot(dir.path(), &laptop)).unwrap()).unwrap();
        assert!(!own.files.contains_key(refused));
        assert!(!own.edits.unwrap().contains_key(refused));
    }

    /// A script that is already there under such a name is not synced, and the page says so.
    #[test]
    fn a_script_here_with_a_refused_name_is_named_and_stays_here() {
        let dir = tempfile::tempdir().unwrap();
        let mut desk = Machine::new(dir.path(), "desk", "");
        let mut laptop = with_windows_names(|| Machine::new(dir.path(), "laptop", ""));
        laptop.write("layouts/aux.js", TEXT);
        rounds(&mut [&mut laptop, &mut desk]);
        assert!(page_names(&laptop, "aux.js"), "{:?}", laptop.page_error());
        assert_eq!(laptop.text("layouts/aux.js").as_deref(), Some(TEXT));
        assert_eq!(desk.text("layouts/aux.js"), None);
    }
}

const OTHER: &str = "0123456789abcdef0123456789abcdef";

/// Writes a snapshot of a Linux computer: a changed setting, one script and `more` in its lists.
fn plant(folder: &Path, shared: &str, more: impl FnOnce(&mut serde_json::Value)) {
    let theirs = folder.join("Tessera/machines").join(OTHER);
    std::fs::create_dir_all(theirs.join("layouts")).unwrap();
    let shared = format!("window-margin-size: 13\n{shared}");
    std::fs::write(theirs.join("shared.yml"), &shared).unwrap();
    std::fs::write(theirs.join("layouts/plain.js"), THEIRS).unwrap();
    let mut manifest = serde_json::json!({
        "format": FORMAT, "machine": OTHER, "label": r"..\..\C:victim", "system": "Linux",
        "generation": 50, "base": {}, "written_at_unix": 0, "open": [],
        "files": {
            "shared.yml": FileDigest::of(shared.as_bytes()),
            "layouts/plain.js": FileDigest::of(THEIRS.as_bytes()),
        },
        "edits": { "window-margin-size": { OTHER: 50 }, "layouts/plain.js": { OTHER: 50 } },
    });
    more(&mut manifest);
    std::fs::write(theirs.join("manifest.json"), manifest.to_string()).unwrap();
}

const THEIRS: &str = "export default 'theirs';";

/// A shortcut key names a layout in free text. The conflict on it is one file of the conflicts folder,
/// on every system, and the answer removes only that file. A key with a path in it is not taken and
/// not passed on.
#[rstest::rstest]
#[case::parent(r"select-x\..\..\victim-layout", false)]
#[case::slashes("select-x/../../victim-layout", false)]
#[case::stream("select-x:victim-layout", true)]
#[case::question("select-a?b-layout", true)]
#[case::long(&format!("select-{}-layout", "a".repeat(240)), true)]
fn a_shortcut_key_is_at_most_one_file_of_the_conflicts_folder(
    #[case] key: &str,
    #[case] taken: bool,
    #[values(false, true)] listed: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(dir.path(), "laptop", "");
    laptop.tick();
    let sync = sync_dir(laptop.state.path());
    let victim = sync.join("victim-layout.json");
    std::fs::write(&victim, "mine").unwrap();
    let shared = format!("'{key}': {{ mod: mod1, key: u }}\n");
    plant(dir.path(), if listed { &shared } else { "" }, |manifest| {
        manifest["edits"][key] = serde_json::json!({ OTHER: 50 });
        if listed {
            manifest["open"] = serde_json::json!([key]);
        }
    });

    rounds(&mut [&mut laptop]);

    let conflicts = || std::fs::read_dir(sync.join("conflicts")).unwrap().count();
    assert_eq!(laptop.page_error(), None);
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    assert_eq!(std::fs::read_to_string(&victim).unwrap(), "mine");
    let conflict = listed && taken;
    assert_eq!(conflicts(), usize::from(conflict));
    if conflict {
        assert_eq!(laptop.conflicts()[0]["key"], key);
        super::losses::resolve(&mut laptop, key, true);
        assert_eq!(conflicts(), 0);
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "mine");
    }
    // A change here publishes what the import took.
    focus_on(&mut laptop);
    let own = snapshot(dir.path(), &laptop);
    assert!(
        std::fs::read_to_string(own.with_file_name("shared.yml"))
            .unwrap()
            .contains("focus-follows-mouse: true")
    );
    let texts = [
        own.clone(),
        own.with_file_name("shared.yml"),
        laptop.config_file.clone(),
    ];
    for file in texts {
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(taken || !text.contains("victim"), "{file:?}: {text}");
    }
    let mut left: Vec<_> = std::fs::read_dir(&sync)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    let own = [
        "base",
        "conflicts",
        "machine-id",
        "settings.json",
        "victim-layout.json",
    ];
    assert_eq!(left, own);
}

/// The files of Windows itself: a snapshot whose names lead out of the folder, or into another
/// file, changes no file but the ones of the scripts folder.
#[cfg(windows)]
#[rstest::rstest]
#[case::drive("layouts/C:victim.js")]
#[case::drive_in_capitals("layouts/C:VICTIM.js")]
#[case::stream("layouts/plain:victim.js")]
#[case::parent(r"layouts/x\..\..\victim.js")]
fn a_name_of_another_file_touches_no_file(#[case] name: &str, #[values(false, true)] listed: bool) {
    let dir = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    // `C:` names the current folder of that drive, so it must be the folder of this test.
    assert!(cwd.path().starts_with(r"C:\"), "{cwd:?}");
    std::env::set_current_dir(cwd.path()).unwrap();
    let mut laptop = Machine::new(dir.path(), "laptop", "");
    laptop.tick();
    plant(dir.path(), "", |manifest| {
        manifest["edits"][name] = serde_json::json!({ OTHER: 50 });
        if listed {
            manifest["files"][name] = serde_json::json!(FileDigest::of(THEIRS.as_bytes()));
        }
    });
    // The text of the snapshot, so that a computer that looks there takes it for the script.
    let victims = [
        cwd.path().join("victim.js"),
        sync_dir(laptop.state.path()).join("victim.js.json"),
        dir.path()
            .join("Tessera/machines")
            .join(OTHER)
            .join("victim.js"),
    ];
    for file in &victims {
        std::fs::write(file, THEIRS).unwrap();
    }

    rounds(&mut [&mut laptop]);
    // Its removal on the other computer is not one of the file here.
    plant(dir.path(), "", |manifest| {
        manifest["generation"] = 60.into();
        manifest["edits"][name] = serde_json::json!({ OTHER: 60 });
    });
    let error = laptop.page_error();
    let taken = !(listed && name.contains('\\'));
    // A path with `\` is no snapshot path on any system, so nothing of that snapshot is taken.
    assert_eq!(laptop.text("layouts/plain.js").is_some(), taken);
    if listed && taken {
        let error = error.unwrap();
        assert!(error.ends_with(name), "{error}");
    }
    rounds(&mut [&mut laptop]);

    for file in &victims {
        let text = std::fs::read_to_string(file).ok();
        assert_eq!(text.as_deref(), Some(THEIRS), "{file:?}");
    }
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    assert_eq!(laptop.page_error(), None);
    let scripts = std::fs::read_dir(laptop.file("layouts")).unwrap();
    let scripts: Vec<_> = scripts.map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(scripts, ["plain.js"]);
}

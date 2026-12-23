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

/// The files of Windows itself: a snapshot whose names lead out of the folder, or into another file,
/// changes no file but the ones of the scripts folder.
#[cfg(windows)]
#[rstest::rstest]
#[case::drive("layouts/C:victim.js")]
#[case::drive_in_capitals("layouts/C:VICTIM.js")]
#[case::stream("layouts/plain:victim.js")]
#[case::parent(r"layouts/x\..\..\victim.js")]
fn a_name_of_another_file_touches_no_file(#[case] name: &str, #[values(false, true)] listed: bool) {
    let other = "0123456789abcdef0123456789abcdef";
    let dir = tempfile::tempdir().unwrap();
    let cwd = tempfile::tempdir().unwrap();
    // `C:` names the current folder of that drive, so it must be the folder of this test.
    assert!(cwd.path().starts_with(r"C:\"), "{cwd:?}");
    std::env::set_current_dir(cwd.path()).unwrap();
    let mut laptop = Machine::new(dir.path(), "laptop", "");
    laptop.tick();
    let mine = "export default 'mine';";
    let victims = [
        cwd.path().join("victim.js"),
        sync_dir(laptop.state.path()).join("victim.js.json"),
        dir.path()
            .join("Tessera/machines")
            .join(other)
            .join("victim.js"),
    ];
    let theirs = dir.path().join("Tessera/machines").join(other);
    std::fs::create_dir_all(theirs.join("layouts")).unwrap();
    for file in &victims {
        std::fs::write(file, mine).unwrap();
    }
    std::fs::write(theirs.join("shared.yml"), "window-margin-size: 13\n").unwrap();
    std::fs::write(theirs.join("layouts/plain.js"), mine).unwrap();
    let mut files = serde_json::json!({
        "shared.yml": FileDigest::of(b"window-margin-size: 13\n"),
        "layouts/plain.js": FileDigest::of(mine.as_bytes()),
    });
    if listed {
        files[name] = serde_json::json!(FileDigest::of(mine.as_bytes()));
    }
    let manifest = serde_json::json!({
        "format": FORMAT, "machine": other, "label": "linux", "system": "Linux",
        "generation": 50, "base": {}, "written_at_unix": 0, "files": files,
        "edits": {
            "window-margin-size": { other: 50 }, "layouts/plain.js": { other: 50 },
            name: { other: 50 },
        },
    });
    std::fs::write(theirs.join("manifest.json"), manifest.to_string()).unwrap();

    rounds(&mut [&mut laptop]);

    for file in &victims {
        assert_eq!(std::fs::read_to_string(file).unwrap(), mine, "{file:?}");
    }
    // A path with `\\` is no snapshot path on any system, so nothing of that snapshot is taken.
    let taken = !(listed && name.contains('\\'));
    assert_eq!(
        laptop.config_text().contains("window-margin-size: 13"),
        taken
    );
    assert_eq!(laptop.text("layouts/plain.js").is_some(), taken);
    let scripts = laptop.file("layouts");
    let scripts = std::fs::read_dir(scripts).map_or(0, |entries| entries.count());
    assert_eq!(scripts, usize::from(taken));
    if listed && taken {
        let error = laptop.page_error().unwrap();
        assert!(error.ends_with(name), "{error}");
    }
}

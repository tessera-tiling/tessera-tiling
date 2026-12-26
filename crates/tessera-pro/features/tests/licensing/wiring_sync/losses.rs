// SPDX-License-Identifier: Elastic-2.0
//! What folder sync must never lose: values it could not read, a lost file, an edit saved by an
//! editor, and the values of an active profile. And foreign input that must stop only itself.
use super::*;
use tessera_app_test_support::assert_eq;
#[cfg(unix)]
use tessera_core::{commands::Command, layout::LayoutId};

const EVENING: &str = "profiles:\n  - name: evening\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      window-margin-size: 15\n";

/// Starts or ends the profile of Monday evening.
fn monday_at(machine: &mut Machine, hour: u8) {
    use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
    use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
    let clock = std::sync::Arc::new(FakeWallClock::default());
    clock.set(Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(hour, 0).unwrap(),
    }));
    machine
        .app
        .install_context_profiles(Box::new(FakeContextProfiles::new(clock)));
}

pub(super) fn monday_evening(machine: &mut Machine) {
    monday_at(machine, 19);
}

pub(super) fn monday_noon(machine: &mut Machine) {
    monday_at(machine, 12);
}

pub(super) fn resolve(machine: &mut Machine, key: &str, take_remote: bool) {
    machine
        .app
        .handle(Input::Preferences(contributed_change(
            SECTION,
            &SyncChange::Resolve {
                key: machine.answer_key(key),
                take_remote,
            },
            false,
        )))
        .result
        .unwrap();
}

/// The profile is active only on the laptop, so no saved setting changed anywhere.
/// `local_profile` keeps the lists apart, as before profiles were shared.
#[rstest::rstest]
#[case::profile_travels(false)]
#[case::profile_only_on_the_laptop(true)]
fn an_active_profile_does_not_change_the_saved_setting_of_another_computer(
    #[case] local_profile: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let (on_desk, on_laptop) = if local_profile {
        ("window-margin-size: 13\n".to_owned(), EVENING)
    } else {
        (format!("window-margin-size: 13\n{EVENING}"), "")
    };
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", on_laptop);
    desk.tick();
    laptop.tick();
    desk.edit(&on_desk);
    laptop.after(60);
    desk.after(60);
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    monday_evening(&mut laptop);
    laptop.tick();
    assert_eq!(
        laptop.app.active_profile().map(|p| p.as_str().to_owned()),
        Some("evening".to_owned())
    );
    rounds(&mut [&mut laptop, &mut desk]);
    let base_value = |text: &str| {
        text.lines()
            .find(|line| line.starts_with("window-margin-size:"))
            .map(str::to_owned)
    };
    assert_eq!(
        (
            base_value(&desk.config_text()),
            base_value(&laptop.config_text()),
            desk.conflicts(),
        ),
        (
            Some("window-margin-size: 13".to_owned()),
            Some("window-margin-size: 13".to_owned()),
            serde_json::json!([]),
        )
    );
}

/// Why a synced file cannot be read now.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Unread {
    #[cfg(unix)]
    FolderWithoutPermission,
    #[cfg(unix)]
    FileWithoutPermission,
    FolderIsAFile,
    FileOverTheLimit,
    FileIsNotText,
}

/// Three versions of the synced file `name`.
fn versions(name: &str) -> [String; 3] {
    [1, 2, 3].map(|at| match name.starts_with("sessions/") {
        true => session("work", at),
        false => format!("export default '{at}';"),
    })
}

/// A file that this computer cannot read now was not removed by the user.
#[rstest::rstest]
#[cfg_attr(unix, case::folder_without_permission(Unread::FolderWithoutPermission))]
#[cfg_attr(unix, case::file_without_permission(Unread::FileWithoutPermission))]
#[case::folder_is_a_file(Unread::FolderIsAFile)]
#[case::file_over_the_limit(Unread::FileOverTheLimit)]
#[case::file_is_not_text(Unread::FileIsNotText)]
fn a_file_that_cannot_be_read_is_not_removed_elsewhere(
    #[case] fault: Unread,
    #[values("layouts/grid.js", "sessions/work.json")] name: &str,
) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let [text, ..] = versions(name);
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.write(name, &text);
    desk.tick();
    laptop.tick();
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(laptop.text(name), Some(text.clone()));
    let file = laptop.file(name);
    let folder = file.parent().unwrap().to_path_buf();
    let away = folder.with_extension("away");
    #[cfg(unix)]
    let allow = |path: &Path, mode| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    match fault {
        #[cfg(unix)]
        Unread::FolderWithoutPermission => allow(&folder, 0o000),
        #[cfg(unix)]
        Unread::FileWithoutPermission => allow(&file, 0o000),
        Unread::FolderIsAFile => {
            std::fs::rename(&folder, &away).unwrap();
            std::fs::write(&folder, "no folder").unwrap();
        }
        Unread::FileOverTheLimit => laptop.write(name, &"x".repeat(300 * 1024)),
        Unread::FileIsNotText => std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap(),
    }

    laptop.edit("hud-duration-ms: 2500\n");
    rounds(&mut [&mut desk, &mut laptop]);
    let told = laptop.page_error().unwrap_or_default();
    match fault {
        #[cfg(unix)]
        Unread::FolderWithoutPermission => allow(&folder, 0o755),
        #[cfg(unix)]
        Unread::FileWithoutPermission => allow(&file, 0o644),
        Unread::FolderIsAFile => {
            std::fs::remove_file(&folder).unwrap();
            std::fs::rename(&away, &folder).unwrap();
        }
        Unread::FileOverTheLimit | Unread::FileIsNotText => laptop.write(name, &text),
    }

    assert!(desk.config_text().contains("hud-duration-ms: 2500"));
    assert_eq!(desk.text(name), Some(text.clone()));
    let kind = name.split('/').next().unwrap();
    assert!(told.contains(kind), "the page names the file: {told}");
    rounds(&mut [&mut desk, &mut laptop]);
    for machine in [&desk, &laptop] {
        assert_eq!(machine.text(name), Some(text.clone()));
        assert_eq!(machine.conflicts(), serde_json::json!([]));
        assert_eq!(machine.page_error(), None);
    }
}

#[test]
fn a_missing_configuration_file_resets_no_other_computer() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.tick();
    laptop.tick();
    desk.edit("window-margin-size: 13\ntheme: dark\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    std::fs::remove_file(&laptop.config_file).unwrap();
    laptop.app.handle(Input::Reload).result.unwrap();
    laptop.tick();
    rounds(&mut [&mut desk, &mut laptop]);
    let text = desk.config_text();
    assert!(
        text.contains("window-margin-size: 13") && text.contains("theme: dark"),
        "conflicts {}\n{text}",
        desk.conflicts()
    );
}

/// Writes a snapshot of another computer with the digests that belong to it.
fn plant(folder: &Path, machine: &str, generation: u64, shared: &str, edits: serde_json::Value) {
    plant_as("phone", folder, machine, generation, shared, edits);
}

fn plant_as(
    label: &str,
    folder: &Path,
    machine: &str,
    generation: u64,
    shared: &str,
    edits: serde_json::Value,
) {
    let dir = folder.join("Tessera/machines").join(machine);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("shared.yml"), shared).unwrap();
    let digest = FileDigest::of(shared.as_bytes());
    let manifest = serde_json::json!({
        "format": FORMAT, "machine": machine, "label": label, "system": "Linux",
        "generation": generation, "base": {}, "written_at_unix": 0,
        "files": {"shared.yml": digest}, "edits": edits,
    });
    std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
}

const PHONE: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn a_generation_at_the_limit_does_not_stop_sync() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.tick();
    laptop.tick();
    plant(f, PHONE, u64::MAX, "{}\n", serde_json::json!({}));
    rounds(&mut [&mut desk, &mut laptop]);
    laptop.edit("hud-duration-ms: 1500\n");
    rounds(&mut [&mut desk, &mut laptop]);
    laptop.edit("hud-duration-ms: 2500\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(
        desk.config_text().contains("hud-duration-ms: 2500"),
        "{}",
        desk.config_text()
    );
}

#[rstest::rstest]
#[case::not_yaml("hud-duration-ms: [\n")]
#[case::wrong_type("window-margin-size: [1, 2]\n")]
#[case::out_of_range("window-margin-size: 99999999999999999999\n")]
#[case::negative("window-margin-size: -5\n")]
fn a_broken_snapshot_stops_only_itself(#[case] shared: &str) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.tick();
    laptop.tick();
    plant(
        f,
        PHONE,
        900,
        shared,
        serde_json::json!({"hud-duration-ms": {PHONE: 900}, "window-margin-size": {PHONE: 900}}),
    );
    desk.edit("focus-follows-mouse: true\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(
        laptop.config_text().contains("focus-follows-mouse: true"),
        "{}\n{}",
        laptop.app.sync_report()["last_error"],
        laptop.config_text()
    );
}

/// The user saves the file in an editor; an import comes before the reload. The other computer
/// gets the edit, or both list the setting when it changed there too.
#[rstest::rstest]
#[case::another_setting("hud-duration-ms", 2500)]
#[case::the_same_setting("window-margin-size", 5)]
fn an_edit_in_an_editor_before_an_import_is_published_or_listed(
    #[case] key: &str,
    #[case] value: u32,
) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.tick();
    laptop.tick();
    desk.edit(&format!("{key}: {value}\n"));
    std::fs::write(
        &laptop.config_file,
        "layouts:\n  - tall\nwindow-margin-size: 9\n",
    )
    .unwrap();
    laptop.after(60);
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(laptop.config_text().contains("window-margin-size: 9"));
    let same = key == "window-margin-size";
    assert_eq!(desk.config_text().contains("window-margin-size: 9"), !same);
    assert!(same || laptop.config_text().contains("hud-duration-ms: 2500"));
    for machine in [&desk, &laptop] {
        assert_eq!(machine.conflicts().to_string().contains(key), same);
    }
}

#[test]
fn the_page_lists_the_value_that_an_answer_replaces() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.tick();
    laptop.tick();
    desk.edit("hud-duration-ms: 2500\n");
    laptop.edit("hud-duration-ms: 1500\n");
    assert_eq!(laptop.conflicts()[0]["local"], 1500);
    laptop.edit("hud-duration-ms: 1700\n");
    laptop.after(60);
    let listed = laptop.conflicts()[0]["local"].clone();
    resolve(&mut laptop, "hud-duration-ms", true);
    assert!(laptop.config_text().contains("hud-duration-ms: 2500"));
    assert_eq!(
        listed, 1700,
        "1700 was replaced and the page listed {listed}"
    );
}

/// The name comes from the folder and goes to a terminal and to a window.
#[test]
fn the_name_of_another_computer_holds_no_control_character() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let name = format!("phone\u{1b}]0;title\u{7}\u{202e}\n{}", "x".repeat(100_000));
    plant_as(&name, f, PHONE, 5, "{}\n", serde_json::json!({}));
    desk.tick();
    let label = desk.app.sync_report()["machines"][0]["label"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        label.chars().count() <= 256 && !label.chars().any(|c| c.is_control() || c == '\u{202e}'),
        "{} characters, starts {:?}",
        label.chars().count(),
        label.chars().take(24).collect::<String>()
    );
}

/// The folder is there and holds the snapshots; only the write is refused.
#[cfg(unix)]
#[test]
fn a_folder_that_refuses_a_write_is_not_called_missing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(dir.path(), "desk", "");
    desk.tick();
    let own = snapshot(dir.path(), &desk).parent().unwrap().to_path_buf();
    std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o555)).unwrap();
    desk.edit("hud-duration-ms: 2500\n");
    let page = state(&preferences_model(&desk.app));
    std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(desk.config_text().contains("hud-duration-ms: 2500"));
    assert!(page.last_error.is_some());
    assert!(
        !page.unreachable,
        "the page says the folder cannot be found"
    );
}

/// A change of another computer never replaces a file that this one cannot read: nobody knows
/// whether the user changed it. The user learns which file it is.
#[rstest::rstest]
#[case::synced_before(true)]
#[case::never_synced(false)]
fn a_change_does_not_replace_a_file_that_cannot_be_read(
    #[case] synced: bool,
    #[values("layouts/grid.js", "sessions/work.json")] name: &str,
) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let [first, second, mine] = versions(name);
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    if synced {
        desk.write(name, &first);
    }
    desk.tick();
    laptop.tick();
    let large = "x".repeat(300 * 1024);
    laptop.write(name, &large);
    laptop.after(60);
    let told = laptop.page_error().unwrap();
    assert!(
        told.ends_with(name.split('/').next_back().unwrap()),
        "{told}"
    );
    desk.write(name, &second);
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(laptop.text(name), Some(large.clone()));
    assert_eq!(desk.text(name), Some(second.clone()));
    assert_eq!(laptop.conflicts()[0]["key"], name);
    for take_remote in [true, false] {
        let answer = SyncChange::Resolve {
            key: laptop.answer_key(name),
            take_remote,
        };
        let refused = laptop
            .app
            .handle(Input::Preferences(contributed_change(
                SECTION, &answer, false,
            )))
            .result;
        assert!(refused.is_err(), "the file was not shown");
    }
    assert_eq!(laptop.text(name), Some(large));
    laptop.write(name, &mine);
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(laptop.conflicts()[0]["local"], mine);
    assert_eq!(desk.conflicts()[0]["key"], name);
    resolve(&mut laptop, name, true);
    rounds(&mut [&mut desk, &mut laptop]);
    for machine in [&desk, &laptop] {
        assert_eq!(machine.text(name), Some(second.clone()));
        assert_eq!(machine.conflicts(), serde_json::json!([]));
        assert_eq!(machine.page_error(), None);
    }
}

/// The whole settings folder is gone, with an edit that no other computer read yet. A setting
/// saved before sync runs again does not hide that the file was missing.
#[rstest::rstest]
#[case::at_once(false)]
#[case::after_a_new_setting(true)]
fn a_lost_settings_folder_comes_back_with_its_last_edit(#[case] saved_first: bool) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.write("layouts/grid.js", "export default 'grid';");
    desk.write("sessions/work.json", &session("work", 1));
    desk.tick();
    laptop.tick();
    desk.edit("theme: dark\n");
    rounds(&mut [&mut desk, &mut laptop]);
    laptop.edit("theme: dark\nwindow-margin-size: 13\n");
    for name in ["layouts", "sessions"] {
        std::fs::remove_dir_all(laptop.file(name)).unwrap();
    }
    std::fs::remove_file(&laptop.config_file).unwrap();
    laptop.app.handle(Input::Reload).result.unwrap();
    if saved_first {
        laptop
            .app
            .handle(Input::Preferences(PreferencesChange::SetFocusFollowsMouse(
                true,
            )))
            .result
            .unwrap();
    }
    laptop.tick();
    let told = laptop.restored();
    let named = ["layouts", "sessions", "tessera.yml"].map(|name| laptop.file(name));
    assert_eq!(told, named.map(|path| path.display().to_string()));
    rounds(&mut [&mut laptop, &mut desk]);
    restart(&mut laptop);
    assert_eq!(
        laptop.restored(),
        told,
        "the notice stays until it is closed"
    );
    assert_eq!(
        laptop.app.sync_report()["restored"],
        serde_json::json!(told)
    );
    let close = contributed_change(SECTION, &SyncChange::CloseRestored, false);
    laptop.app.handle(Input::Preferences(close)).result.unwrap();
    laptop.after(60);
    for machine in [&desk, &laptop] {
        assert!(machine.restored().is_empty());
    }
    for machine in [&desk, &laptop] {
        let text = machine.config_text();
        assert!(text.contains("theme: dark"), "{text}");
        assert!(text.contains("window-margin-size: 13"), "{text}");
        assert_eq!(text.contains("focus-follows-mouse: true"), saved_first);
        assert!(machine.text("layouts/grid.js").is_some());
        assert!(machine.text("sessions/work.json").is_some());
        assert_eq!(machine.conflicts(), serde_json::json!([]));
        assert_eq!(machine.page_error(), None);
    }
}

/// A setting that the lost file kept on this computer is no edit when the file comes back.
#[test]
fn a_lost_file_with_a_pinned_setting_lists_no_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let pin = "sync-local-keys:\n  - window-margin-size\n";
    let mut laptop = Machine::new(f, "laptop", pin);
    desk.tick();
    laptop.tick();
    desk.edit("window-margin-size: 13\n");
    rounds(&mut [&mut desk, &mut laptop]);
    std::fs::remove_file(&laptop.config_file).unwrap();
    laptop.app.handle(Input::Reload).result.unwrap();
    rounds(&mut [&mut laptop, &mut desk]);
    assert!(desk.config_text().contains("window-margin-size: 13"));
    assert_eq!(desk.conflicts(), serde_json::json!([]));
}

/// An import writes the file, and the profile stays on top of it.
#[test]
fn a_setting_imported_under_an_active_profile_takes_effect_when_it_ends() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", EVENING);
    desk.tick();
    laptop.tick();
    monday_evening(&mut laptop);
    rounds(&mut [&mut laptop, &mut desk]);
    let set = laptop.config_text().contains("window-margin-size: 15");
    desk.edit(&format!("window-margin-size: 20\n{EVENING}"));
    rounds(&mut [&mut laptop, &mut desk]);
    assert!(set, "the profile sets the gap");
    for machine in [&desk, &laptop] {
        assert!(machine.config_text().contains("\nwindow-margin-size: 20"));
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
    let gap = |machine: &Machine| machine.app.config().window_margin_size;
    assert_eq!(gap(&laptop), 15);
    monday_noon(&mut laptop);
    laptop.tick();
    assert_eq!(gap(&laptop), 20);
}

/// The answer replaces only the value that was listed.
#[test]
fn an_answer_is_refused_once_when_an_editor_changed_the_setting() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.tick();
    laptop.tick();
    desk.edit("hud-duration-ms: 2500\n");
    laptop.edit("hud-duration-ms: 1500\n");
    std::fs::write(
        &laptop.config_file,
        "layouts:\n  - tall\nhud-duration-ms: 1700\n",
    )
    .unwrap();
    let answer = SyncChange::Resolve {
        key: laptop.answer_key("hud-duration-ms"),
        take_remote: true,
    };
    let change = contributed_change(SECTION, &answer, false);
    assert!(
        laptop
            .app
            .handle(Input::Preferences(change))
            .result
            .is_err()
    );
    assert!(laptop.config_text().contains("hud-duration-ms: 1700"));
    assert_eq!(laptop.conflicts()[0]["local"], 1700);
    resolve(&mut laptop, "hud-duration-ms", true);
    assert!(laptop.config_text().contains("hud-duration-ms: 2500"));
}

/// The laptop changes a setting and deletes a script while it runs the version that writes no
/// edits. The desk did not read that before the laptop updates again and publishes.
#[test]
fn a_change_made_with_an_older_version_is_not_lost_when_that_computer_updates() {
    use super::format_1::Former;
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.tick();
    laptop.tick();
    laptop.edit("window-margin-size: 13\n");
    laptop.write("layouts/grid.js", "export default 'grid';");
    laptop.after(60);
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(desk.text("layouts/grid.js").is_some());

    std::fs::write(
        &laptop.config_file,
        "layouts:\n  - tall\nwindow-margin-size: 20\n",
    )
    .unwrap();
    std::fs::remove_file(laptop.file("layouts/grid.js")).unwrap();
    Former::new(&laptop, f).poll();
    laptop.app.handle(Input::Reload).result.unwrap();
    let state = sync_dir(laptop.state.path());
    laptop.app.open_sync(Some(state));
    rounds(&mut [&mut laptop, &mut desk]);

    assert!(laptop.config_text().contains("window-margin-size: 20"));
    assert!(desk.config_text().contains("window-margin-size: 20"));
    assert_eq!(laptop.text("layouts/grid.js"), None);
    let listed =
        [&desk, &laptop].map(|machine| machine.conflicts().to_string().contains("layouts/grid.js"));
    assert!(listed.contains(&true) || desk.text("layouts/grid.js").is_none());
}

/// The desk replaces the value that both computers had, and both update before that edit was
/// published. The laptop did not touch the setting.
#[test]
fn an_edit_from_before_an_update_replaces_the_value_that_both_had() {
    use super::format_1::Former;
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut laptop = Machine::new(one.path(), "laptop", "");
    let mut desk = Machine::new(two.path(), "desk", "");
    let poll = |machine: &Machine, own: &Path, other: &Path| {
        Former::new(machine, own).poll();
        deliver(machine, own, other);
    };
    let save = |machine: &Machine, text: &str| {
        std::fs::write(&machine.config_file, format!("layouts:\n  - tall\n{text}")).unwrap();
    };
    poll(&laptop, one.path(), two.path());
    poll(&desk, two.path(), one.path());
    save(&laptop, "window-margin-size: 13\n");
    poll(&laptop, one.path(), two.path());
    poll(&desk, two.path(), one.path());
    save(&desk, "window-margin-size: 17\n");
    save(
        &laptop,
        "window-margin-size: 13\nfocus-follows-mouse: true\n",
    );
    poll(&laptop, one.path(), two.path());
    for machine in [&mut laptop, &mut desk] {
        let state = sync_dir(machine.state.path());
        machine.app.handle(Input::Reload).result.unwrap();
        machine.app.open_sync(Some(state));
    }
    for _ in 0..3 {
        laptop.after(60);
        deliver(&laptop, one.path(), two.path());
        desk.after(60);
        deliver(&desk, two.path(), one.path());
    }
    for machine in [&laptop, &desk] {
        let text = machine.config_text();
        assert!(text.contains("window-margin-size: 17"), "{text}");
        assert!(text.contains("focus-follows-mouse: true"), "{text}");
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// The laptop shares a session while the desk runs the version that does not sync them. The
/// session is there after the first poll of the updated desk, or both list the name.
#[rstest::rstest]
#[case::the_desk_has_none(None)]
#[case::the_desk_has_its_own(Some(2))]
fn an_update_brings_the_sessions_already_shared(#[case] own: Option<u64>) {
    use super::format_1::Former;
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let name = "sessions/work.json";
    let mut laptop = Machine::new(f, "laptop", "");
    let mut desk = Machine::new(f, "desk", "");
    Former::new(&laptop, f).poll();
    Former::new(&desk, f).poll();
    laptop.write(name, &session("work", 1));
    let state = sync_dir(laptop.state.path());
    laptop.app.open_sync(Some(state));
    laptop.tick();
    if let Some(at) = own {
        desk.write(name, &session("work", at));
    }
    for _ in 0..2 {
        Former::new(&desk, f).poll();
        laptop.after(60);
    }

    desk.app.handle(Input::Reload).result.unwrap();
    let state = sync_dir(desk.state.path());
    desk.app.open_sync(Some(state));
    desk.tick();

    assert_eq!(desk.text(name), Some(session("work", own.unwrap_or(1))));
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(laptop.text(name), Some(session("work", 1)));
    for machine in [&laptop, &desk] {
        let listed = machine.conflicts().to_string().contains(name);
        assert_eq!(listed, own.is_some());
    }
}

/// The laptop starts sync with the released version while it holds another value, saved or built
/// in: that version lists a conflict and keeps the value. Both update before anybody answers.
/// Then the answer of either computer reaches the other one.
#[rstest::rstest]
fn an_update_does_not_answer_an_open_conflict(
    #[values(false, true)] desk_first: bool,
    #[values(None, Some(5))] own: Option<u32>,
    #[values(false, true)] desk_answers: bool,
    #[values(false, true)] take_remote: bool,
) {
    use super::format_1::Former;
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let own = own.map_or_else(String::new, |own| format!("window-margin-size: {own}\n"));
    let mut desk = Machine::new(f, "desk", "window-margin-size: 13\n");
    let mut laptop = Machine::new(f, "laptop", &own);
    Former::new(&desk, f).poll();
    Former::new(&laptop, f).poll();
    assert_eq!(laptop.conflicts()[0]["remote"], 13);
    restart(&mut desk);
    restart(&mut laptop);
    if desk_first {
        rounds(&mut [&mut desk, &mut laptop]);
    } else {
        rounds(&mut [&mut laptop, &mut desk]);
    }
    assert!(gap(&desk) == Some(13) && gap(&laptop) != Some(13));
    for machine in [&desk, &laptop] {
        assert_eq!(machine.conflicts()[0]["key"], "window-margin-size");
    }

    let (answers, other) = match desk_answers {
        true => (&mut desk, &laptop),
        false => (&mut laptop, &desk),
    };
    let want = gap(if take_remote { other } else { answers });
    resolve(answers, "window-margin-size", take_remote);
    rounds(&mut [&mut desk, &mut laptop]);
    for machine in [&desk, &laptop] {
        assert_eq!(gap(machine), want);
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// A pipe has no end: neither the shared folder nor a folder of this computer holds the session.
#[cfg(unix)]
#[rstest::rstest]
#[case::in_the_shared_folder(None)]
#[case::in_the_scripts_folder(Some("layouts/a.js"))]
fn a_pipe_does_not_hold_the_session(#[case] own: Option<&'static str>) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().to_path_buf();
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut desk = Machine::new(&f, "desk", "");
        let phone = f.join("Tessera/machines/0123456789abcdef0123456789abcdef");
        let pipe = own.map_or_else(|| phone.join("manifest.json"), |name| desk.file(name));
        std::fs::create_dir_all(pipe.parent().unwrap()).unwrap();
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        desk.edit("window-margin-size: 13\n");
        let own = std::fs::read_to_string(snapshot(&f, &desk).with_file_name("shared.yml"));
        done.send((desk.page_error(), own.unwrap())).unwrap();
    });
    let (told, own_snapshot) = wait.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(told.unwrap().contains(own.unwrap_or("manifest.json")));
    assert!(own_snapshot.contains("window-margin-size: 13"));
}

/// A script that is a link to a file elsewhere is synced like any other script.
#[cfg(unix)]
#[test]
fn a_linked_script_is_synced() {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let elsewhere = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(elsewhere.path(), "export default 'linked';").unwrap();
    std::fs::create_dir_all(desk.file("layouts")).unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), desk.file("layouts/a.js")).unwrap();
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(
        laptop.text("layouts/a.js").as_deref(),
        Some("export default 'linked';")
    );
}

/// The page listed the script; an editor saved, removed or did not touch it before the answer.
/// The second answer is for the text that is listed then.
#[rstest::rstest]
#[case::saved(Some("export default 'second';"))]
#[case::removed(None)]
fn an_answer_does_not_replace_a_script_saved_after_the_list(#[case] later: Option<&str>) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let name = "layouts/grid.js";
    desk.write(name, "export default 'desk';");
    laptop.write(name, "export default 'first';");
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(laptop.conflicts()[0]["local"], "export default 'first';");
    let key = laptop.answer_key(name);
    match later {
        Some(text) => laptop.write(name, text),
        None => std::fs::remove_file(laptop.file(name)).unwrap(),
    }
    let answer = SyncChange::Resolve {
        key,
        take_remote: true,
    };
    let change = contributed_change(SECTION, &answer, false);
    let result = laptop.app.handle(Input::Preferences(change)).result;
    assert!(result.is_err());
    assert_eq!(laptop.text(name).as_deref(), later);
    assert_eq!(laptop.conflicts()[0]["local"].as_str(), later);
    resolve(&mut laptop, name, true);
    assert_eq!(laptop.text(name).as_deref(), Some("export default 'desk';"));
}

thread_local! {
    /// What an editor does to the script `layouts/a.js` while an import runs: saves or removes it.
    static EDITOR: std::cell::Cell<Option<Option<&'static str>>> = const { std::cell::Cell::new(None) };
}

/// An import writes the settings first, so the flush of that folder is a moment in its middle.
fn an_editor_saves_meanwhile(folder: &Path) -> std::io::Result<()> {
    let script = folder.join("layouts/a.js");
    match EDITOR.take() {
        Some(Some(text)) => {
            std::fs::create_dir_all(folder.join("layouts"))?;
            std::fs::write(script, text)
        }
        Some(None) => std::fs::remove_file(script),
        None => Ok(()),
    }
}

/// The desk changes or removes a script, or makes a new one. The laptop saves it in an editor while
/// it imports that: each computer keeps its own, and both ask.
#[rstest::rstest]
#[case::both_change(Some("v1"), Some("desk"), Some("laptop"))]
#[case::removed_by_the_desk(Some("v1"), None, Some("laptop"))]
#[case::removed_by_the_laptop(Some("v1"), Some("desk"), None)]
#[case::new_on_both(None, Some("desk"), Some("laptop"))]
fn a_script_saved_during_an_import_is_not_replaced(
    #[case] before: Option<&str>,
    #[case] desk_text: Option<&str>,
    #[case] laptop_text: Option<&'static str>,
) {
    let name = "layouts/a.js";
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    desk.write("layouts/other.js", "other");
    if let Some(text) = before {
        desk.write(name, text);
    }
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(laptop.text(name).as_deref(), before);
    match desk_text {
        Some(text) => desk.write(name, text),
        None => std::fs::remove_file(desk.file(name)).unwrap(),
    }
    desk.edit("window-margin-size: 13\n");

    laptop.app.set_directory_flush(an_editor_saves_meanwhile);
    EDITOR.set(Some(laptop_text));
    laptop.after(60);
    assert_eq!(EDITOR.take(), None, "the import wrote the settings");
    assert_eq!(laptop.text(name).as_deref(), laptop_text);
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(laptop.text(name).as_deref(), laptop_text);
    assert_eq!(desk.text(name).as_deref(), desk_text);
    for (machine, other) in [(&laptop, desk_text), (&desk, laptop_text)] {
        assert_eq!(machine.conflicts()[0]["key"], name);
        assert_eq!(machine.conflicts()[0]["remote"].as_str(), other);
        assert!(machine.config_text().contains("window-margin-size: 13"));
    }

    resolve(&mut laptop, name, true);
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&laptop, &desk] {
        assert_eq!(machine.text(name).as_deref(), desk_text);
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// The desk changes the setting again instead of answering: the laptop still asks its user, and
/// the value that nobody chose to drop stays there.
#[rstest::rstest]
fn a_later_edit_does_not_answer_an_open_conflict(#[values(None, Some(5))] own: Option<u32>) {
    use super::format_1::Former;
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let saved = own.map_or_else(String::new, |own| {
        format!(
            "window-margin-size: {own}
"
        )
    });
    let mut desk = Machine::new(
        f,
        "desk",
        "window-margin-size: 13
",
    );
    let mut laptop = Machine::new(f, "laptop", &saved);
    Former::new(&desk, f).poll();
    Former::new(&laptop, f).poll();
    Former::new(&desk, f).poll();
    restart(&mut desk);
    desk.edit(
        "window-margin-size: 17
",
    );
    restart(&mut laptop);
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(gap(&laptop), own);
    assert_eq!(laptop.conflicts()[0]["remote"], 17);
}

/// The saved gap; an explicit 0 is the built-in value, like an absent key.
fn gap(machine: &Machine) -> Option<u32> {
    let text = machine.config_text();
    let line = text
        .lines()
        .find_map(|line| line.strip_prefix("window-margin-size: "));
    line.map(|value| value.parse().unwrap())
        .filter(|value| *value != 0)
}

/// The save of a change fails, for example on a full disk. Sync polls meanwhile, and later brings a
/// setting of the other computer or the lost settings file: the change stays, and one notice is shown.
#[cfg(unix)]
#[rstest::rstest]
fn a_change_whose_save_failed_stays(
    #[values(
        Command::SelectLayout(LayoutId::Wide),
        Command::ExpandMain,
        Command::IncreaseMainPaneCount,
        Command::IncreaseWindowMaxCount,
        Command::SavePreset("mine".into()),
        Command::ToggleFocusFollowsMouse
    )]
    change: Command,
    #[values(false, true)] file_lost: bool,
) {
    use std::os::unix::fs::PermissionsExt;
    let [kept, failed] = [false, true].map(|fails| {
        let dir = tempfile::tempdir().unwrap();
        let (mut desk, mut laptop) = pair(dir.path());
        desk.edit("window-margin-size: 13\n");
        rounds(&mut [&mut desk, &mut laptop]);
        if file_lost {
            std::fs::remove_file(&laptop.config_file).unwrap();
            laptop.app.handle(Input::Reload).result.unwrap();
        }
        let own = laptop.config_file.parent().unwrap().to_path_buf();
        let allow = |mode| {
            std::fs::set_permissions(&own, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        if fails {
            allow(0o555);
            assert!(
                std::fs::File::create(own.join("probe")).is_err(),
                "not as root"
            );
        }
        let mut notices = 0;
        for input in [Input::Command(change.clone()), Input::Tick, Input::Tick] {
            let handled = laptop.app.handle(input);
            handled.result.unwrap();
            // Its text depends on the kind of the change, and tessera-app checks it.
            notices += handled.feedback.iter().filter(|n| n.unasked).count();
            laptop.clock.advance(Duration::from_secs(60));
        }
        assert_eq!(notices, usize::from(fails));
        allow(0o755);
        if !file_lost {
            desk.edit("window-margin-size: 20\n");
        }
        rounds(&mut [&mut desk, &mut laptop]);
        let in_force = laptop.app.config().clone();
        assert_eq!(in_force.window_margin_size, if file_lost { 13 } else { 20 });
        restart(&mut laptop);
        assert_eq!(laptop.app.config(), &in_force, "the file has it too");
        in_force
    });
    assert_eq!(failed, kept);
}

#[rstest::rstest]
#[case::check_value(serde_json::json!({"revision": 2}))]
#[case::explicit_absence(serde_json::Value::Null)]
fn sync_conflict_value_is_checked_before_use(#[case] remote: serde_json::Value) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let name = "layouts/grid.js";
    let mine = "export default 'mine';";
    desk.write(name, "export default 'desk';");
    laptop.write(name, mine);
    rounds(&mut [&mut desk, &mut laptop]);

    let file = "layouts%2Fgrid.js.json";
    let path = sync_dir(laptop.state.path()).join("conflicts").join(file);
    let mut record = laptop.conflict(file);
    record["remote"] = remote.clone();
    let bytes = serde_json::to_vec(&record).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    assert_eq!(laptop.conflicts()[0]["local"], mine);

    let answer = SyncChange::Resolve {
        key: laptop.answer_key(name),
        take_remote: true,
    };
    let change = contributed_change(SECTION, &answer, false);
    let result = laptop.app.handle(Input::Preferences(change)).result;
    if remote.is_null() {
        result.unwrap();
        assert!(!laptop.file(name).try_exists().unwrap());
    } else {
        assert!(result.is_err());
        assert_eq!(laptop.text(name).as_deref(), Some(mine));
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        resolve(&mut laptop, name, false);
        assert_eq!(laptop.text(name).as_deref(), Some(mine));
    }
    assert!(!path.try_exists().unwrap());
}

fn status_key(machine: &mut Machine, key: &str) -> String {
    use tessera_control::{LocalRequest, Request};
    let status = crate::control_sync::ask(&mut machine.app, Request::Local(LocalRequest::ReadSync));
    let conflict = &status["sync"]["conflicts"][0];
    assert_eq!(conflict["key"], key);
    conflict["answer_key"].as_str().unwrap().to_owned()
}

/// What `tessera sync status` prints for the answer: no part of a file name.
fn stamp(answer_key: &str) -> String {
    answer_key.split(':').next().unwrap().to_owned()
}

fn answer_from_status(machine: &mut Machine, key: String) -> serde_json::Value {
    use tessera_control::{LocalRequest, Request};
    crate::control_sync::ask(
        &mut machine.app,
        Request::Local(LocalRequest::ResolveSyncConflict {
            key,
            take_remote: true,
        }),
    )
}

#[rstest::rstest]
fn a_file_saved_since_status_stays_here(
    #[values("layouts/grid.js", "sessions/work.json")] name: &str,
    #[values(false, true)] another_reader: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let [other, first, later] = versions(name);
    desk.write(name, &other);
    laptop.write(name, &first);
    rounds(&mut [&mut desk, &mut laptop]);
    let key = status_key(&mut laptop, name);
    laptop.write(name, &later);
    if another_reader {
        status_key(&mut laptop, name);
    }
    // Two readers saw the old text: the refusal of one does not let the other one through.
    for old in [key.clone(), stamp(&key), key, name.to_owned()] {
        let refused = answer_from_status(&mut laptop, old);
        assert_eq!(
            refused["error_id"],
            tessera_i18n::ids::ERROR_CONFIG_CHANGED_DURING_SAVE.as_str()
        );
        assert_eq!(std::fs::read(laptop.file(name)).unwrap(), later.as_bytes());
    }
    let current = stamp(&status_key(&mut laptop, name));
    assert_eq!(answer_from_status(&mut laptop, current)["ok"], true);
    assert_eq!(laptop.text(name), Some(other));
}

#[rstest::rstest]
fn a_setting_saved_since_status_stays_here(#[values(false, true)] another_reader: bool) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    desk.edit("hud-duration-ms: 2500\n");
    laptop.edit("hud-duration-ms: 1500\n");
    let name = "hud-duration-ms";
    let key = status_key(&mut laptop, name);
    laptop.edit("hud-duration-ms: 1700\n");
    let saved = laptop.config_text();
    if another_reader {
        status_key(&mut laptop, name);
    }
    for old in [key, name.to_owned()] {
        let refused = answer_from_status(&mut laptop, old);
        assert_eq!(
            refused["error_id"],
            tessera_i18n::ids::ERROR_CONFIG_CHANGED_DURING_SAVE.as_str()
        );
        assert_eq!(laptop.config_text(), saved);
    }
    let current = status_key(&mut laptop, name);
    assert_eq!(answer_from_status(&mut laptop, current)["ok"], true);
    assert!(laptop.config_text().contains("hud-duration-ms: 2500"));
}

/// The documented command names only the file. It works while the file is the one that the conflict
/// began with, also after another list, a restart or a new snapshot of the other computer.
#[rstest::rstest]
fn a_plain_answer_replaces_only_the_file_that_the_conflict_began_with(
    #[values("layouts/grid.js", "sessions/work.json")] name: &str,
    #[values(false, true)] edited: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let [other, first, later] = versions(name);
    desk.write(name, &other);
    laptop.write(name, &first);
    rounds(&mut [&mut desk, &mut laptop]);
    let old = status_key(&mut laptop, name);
    if edited {
        laptop.write(name, &later);
    }
    desk.edit("hud-duration-ms: 2500\n");
    rounds(&mut [&mut desk, &mut laptop]);
    restart(&mut laptop);
    status_key(&mut laptop, name);
    if edited {
        for answer in [old, name.to_owned()] {
            let refused = answer_from_status(&mut laptop, answer);
            assert_eq!(
                refused["error_id"],
                tessera_i18n::ids::ERROR_CONFIG_CHANGED_DURING_SAVE.as_str()
            );
            assert_eq!(laptop.text(name).as_ref(), Some(&later));
        }
    } else {
        assert_eq!(answer_from_status(&mut laptop, name.to_owned())["ok"], true);
        assert_eq!(laptop.text(name), Some(other));
    }
}

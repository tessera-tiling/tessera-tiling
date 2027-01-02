// SPDX-License-Identifier: Elastic-2.0
//! A settings file, a synced folder or a file name that is gone from one computer without the
//! user removing it: the other computers keep what they have, and it comes back.
use super::*;
use tessera_app_test_support::assert_eq;
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;

/// How the settings file is lost while Tessera runs.
#[rstest::rstest]
#[case::gone_then_a_setting_saved_on_the_page(None, true)]
#[case::gone_and_nothing_saved(None, false)]
#[case::empty(Some(""), false)]
#[case::empty_then_a_setting_saved_on_the_page(Some(""), true)]
#[case::blank_then_a_setting_saved_on_the_page(Some("\n \n"), true)]
fn a_lost_settings_file_resets_no_computer(
    #[case] left: Option<&str>,
    #[case] saved: bool,
    #[values(false, true)] imports: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    desk.edit("window-margin-size: 13\ntheme: dark\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    match left {
        // What a full disk leaves of a file that a program was writing.
        Some(text) => std::fs::write(&laptop.config_file, text).unwrap(),
        None => std::fs::remove_file(&laptop.config_file).unwrap(),
    }
    if saved {
        let change = PreferencesChange::SetFocusFollowsMouse(true);
        laptop
            .app
            .handle(Input::Preferences(change))
            .result
            .unwrap();
    } else if left.is_some() && !imports {
        laptop.app.handle(Input::Reload).result.unwrap();
    }
    if imports {
        desk.edit("window-margin-size: 13\ntheme: dark\nhud-duration-ms: 2500\n");
    }
    laptop.after(60);
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        // The session holds the settings while the file is gone; a save writes them all.
        if left.is_none() && !saved && !imports && !machine.config_file.exists() {
            assert_eq!(machine.app.config().window_margin_size, 13);
            continue;
        }
        let text = machine.config_text();
        assert!(text.contains("window-margin-size: 13"), "{text}");
        assert!(text.contains("theme: dark"), "{text}");
        assert_eq!(text.contains("focus-follows-mouse: true"), saved, "{text}");
        assert_eq!(text.contains("hud-duration-ms: 2500"), imports, "{text}");
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
    if laptop.config_file.exists() {
        let file = laptop.config_file.display().to_string();
        assert_eq!(laptop.restored(), [file], "the page names what came back");
    }
    assert!(desk.restored().is_empty());
}

const BROKEN: &str = "floating: [a\n";

/// Starts Tessera on `machine` again, with its sessions and a settings file that has an error.
fn start_with_a_broken_file(machine: &mut Machine) {
    let (config, mut app) = licensed_session_with_config(BROKEN);
    // Moved, not copied: sync knows a folder by its identity on the disk.
    let sessions = machine.file("sessions");
    if sessions.exists() {
        std::fs::rename(sessions, config.path().join("sessions")).unwrap();
    }
    app.set_clock(Box::new(machine.clock.clone()));
    app.open_sync(Some(sync_dir(machine.state.path())));
    machine.config_file = config.path().join("tessera.yml");
    machine._config = config;
    machine.app = app;
}

/// A settings file with an error is not lost: what the user takes out of it while correcting it
/// stays out, on every computer.
#[rstest::rstest]
fn a_corrected_settings_file_gets_no_recorded_value(#[values(false, true)] at_the_start: bool) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    desk.edit("window-margin-size: 13\nfloating: [a, b]\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    if at_the_start {
        start_with_a_broken_file(&mut laptop);
    } else {
        std::fs::write(&laptop.config_file, BROKEN).unwrap();
        laptop.app.handle(Input::Reload).result.unwrap_err();
    }
    laptop.after(60);

    // The first poll after the correction is part of the edit.
    laptop.edit("floating: [a]\n");
    laptop.after(60);
    rounds(&mut [&mut laptop, &mut desk]);

    assert_eq!(laptop.config_text(), "layouts:\n  - tall\nfloating: [a]\n");
    assert_eq!(desk.app.config().floating, laptop.app.config().floating);
    assert_ne!(desk.app.config().window_margin_size, 13);
    assert!(laptop.restored().is_empty(), "nothing was lost");
}

/// The user changes something after the settings file was lost and before sync brings it back. The
/// computer then has the same settings as one that never lost the file.
#[rstest::rstest]
#[case::nothing(None)]
#[case::layout(Some(Command::SelectLayout(LayoutId::Wide)))]
#[case::main_size(Some(Command::ExpandMain))]
#[case::main_count(Some(Command::IncreaseMainPaneCount))]
#[case::window_limit(Some(Command::IncreaseWindowMaxCount))]
#[case::preset(Some(Command::SavePreset("mine".into())))]
fn a_change_made_while_the_settings_file_is_away_stays(#[case] change: Option<Command>) {
    let [kept, lost] = [false, true].map(|lost| {
        let dir = tempfile::tempdir().unwrap();
        let (mut desk, mut laptop) = pair(dir.path());
        desk.edit("window-margin-size: 13\n");
        rounds(&mut [&mut desk, &mut laptop]);
        if lost {
            std::fs::remove_file(&laptop.config_file).unwrap();
            laptop.app.handle(Input::Reload).result.unwrap();
        }
        if let Some(change) = change.clone() {
            laptop.app.handle(Input::Command(change)).result.unwrap();
        }
        // The poll after a reload does not wait, the save of the change does.
        laptop.tick();
        rounds(&mut [&mut laptop, &mut desk]);
        assert_eq!(laptop.app.config().window_margin_size, 13);
        assert_eq!(laptop.conflicts(), serde_json::json!([]));
        let in_force = laptop.app.config().clone();
        restart(&mut laptop);
        assert_eq!(laptop.app.config(), &in_force, "the file has it too");
        (in_force, desk.app.config().clone())
    });
    assert_eq!(lost, kept);
}

/// The session holds no preset for a moment, so the one saved then is not the only one.
#[rstest::rstest]
fn a_preset_saved_while_the_settings_file_is_away_drops_no_older_one(
    #[values(false, true)] polled_at_once: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let save = |laptop: &mut Machine, name: &str| {
        let save = Command::SavePreset(name.into());
        laptop.app.handle(Input::Command(save)).result.unwrap();
    };
    save(&mut laptop, "old");
    rounds(&mut [&mut laptop, &mut desk]);
    std::fs::remove_file(&laptop.config_file).unwrap();
    laptop.app.handle(Input::Reload).result.unwrap();
    save(&mut laptop, "new");
    if polled_at_once {
        laptop.tick();
    }
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        let text = machine.config_text();
        assert!(text.contains("  old:") && text.contains("  new:"), "{text}");
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// Keys, shortcuts and modifier groups are one value each: the choice made after the loss is the
/// whole one, and nothing of the recorded one is mixed into it.
#[rstest::rstest]
#[case::mod1(modifiers(1, &["control"]))]
#[case::mod3(modifiers(3, &["shift"]))]
#[case::shortcut(shortcut("<Control>u"))]
#[case::shortcut_off(shortcut(""))]
fn a_shortcut_chosen_while_the_settings_file_is_away_is_the_whole_one(
    #[case] choice: PreferencesChange,
) {
    let [kept, lost] = [false, true].map(|lost| {
        let dir = tempfile::tempdir().unwrap();
        let (mut desk, mut laptop) = pair(dir.path());
        desk.edit(
            "mod1:\n  - command\nmod3:\n  - control\n  - option\nfocus-ccw:\n  mod: mod1\n  key: y\n",
        );
        rounds(&mut [&mut desk, &mut laptop]);
        if lost {
            std::fs::remove_file(&laptop.config_file).unwrap();
            laptop.app.handle(Input::Reload).result.unwrap();
        }
        let choice = Input::Preferences(choice.clone());
        laptop.app.handle(choice).result.unwrap();
        laptop.tick();
        rounds(&mut [&mut laptop, &mut desk]);
        (laptop.app.config().clone(), desk.app.config().clone())
    });
    assert_eq!(lost, kept);
}

/// The recorded keys of `focus-main` are free until the file comes back, and so are the recorded keys
/// of `focus-ccw`, which are the built-in ones of `focus-main`.
#[rstest::rstest]
#[case::recorded_keys("<Alt><Shift>y", ["focus-cw", "focus-main", "focus-ccw"])]
#[case::other_keys("<Control>u", ["focus-main", "focus-ccw", ""])]
fn keys_chosen_while_the_settings_file_is_away_are_given_to_no_other_shortcut(
    #[case] accelerator: &str,
    #[case] holders: [&str; 3],
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    desk.edit("focus-main:\n  mod: mod1\n  key: y\nfocus-ccw:\n  mod: mod1\n  key: m\n");
    rounds(&mut [&mut desk, &mut laptop]);
    std::fs::remove_file(&laptop.config_file).unwrap();
    laptop.app.handle(Input::Reload).result.unwrap();
    let choice = PreferencesChange::SetCommandShortcut {
        command: "focus-cw".into(),
        accelerator: accelerator.into(),
    };
    laptop
        .app
        .handle(Input::Preferences(choice))
        .result
        .unwrap();
    // Each sync polls after a minute; one of them brings the settings back, and only it tells.
    let mut told = Vec::new();
    for _ in 0..3 {
        told.extend(laptop.app.handle(Input::Tick).feedback);
        laptop.clock.advance(Duration::from_secs(60));
    }
    let name = |id| tessera_ui::preferences::command_label(id, laptop.app.localizer());
    let names = ["focus-main", "focus-ccw"].map(name);
    told.retain(|notice| names.iter().any(|name| notice.text.contains(name)));
    let both: Vec<_> = told
        .iter()
        .map(|n| n.text.contains(&names.join(", ")))
        .collect();
    let expected = vec![true; usize::from(holders[0] == "focus-cw")];
    assert_eq!(both, expected, "{told:?}");
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        let bindings = machine.app.config().bindings().unwrap();
        let chord = |binding: &tessera_config::CommandBinding| match binding {
            tessera_config::CommandBinding::Key(keys) => bindings.resolved_chord(keys),
            tessera_config::CommandBinding::Disabled => None,
        };
        let holding = ["y", "m", "j"].map(|key| {
            let keys = tessera_config::KeyBinding {
                modifier: "mod1".into(),
                key: key.into(),
            };
            let keys = bindings.resolved_chord(&keys);
            let commands = bindings.commands.iter();
            let commands = commands.filter(|(_, binding)| chord(binding) == keys);
            let commands: Vec<_> = commands.map(|(command, _)| command.as_str()).collect();
            commands.join(", ")
        });
        assert_eq!(holding, holders);
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

fn modifiers(group: u8, keys: &[&str]) -> PreferencesChange {
    PreferencesChange::SetModifierGroup {
        group,
        modifiers: keys.iter().map(|key| (*key).to_owned()).collect(),
    }
}

fn shortcut(accelerator: &str) -> PreferencesChange {
    PreferencesChange::SetCommandShortcut {
        command: "focus-ccw".into(),
        accelerator: accelerator.into(),
    }
}

/// The user writes the lost file again by hand, with another value in the profile of the same name.
#[test]
fn a_profile_written_again_after_a_loss_is_there_once() {
    let profile = |gap: u32| {
        format!(
            "profiles:\n  - name: evening\n    when:\n      time: {{ days: [mon], from: \"18:00\", to: \"23:00\" }}\n    set:\n      window-margin-size: {gap}\n"
        )
    };
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    laptop.edit(&profile(15));
    rounds(&mut [&mut laptop, &mut desk]);
    std::fs::remove_file(&laptop.config_file).unwrap();
    laptop.app.handle(Input::Reload).result.unwrap();
    laptop.edit(&profile(22));
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&laptop, &desk] {
        let text = machine.config_text();
        assert_eq!(text.matches("evening").count(), 1, "{text}");
        assert!(text.contains("22"), "{text}");
    }
}

const THREE: [&str; 3] = ["a", "b", "c"];

fn name(folder: &str, stem: &str) -> String {
    let end = if folder == "layouts" { "js" } else { "json" };
    format!("{folder}/{stem}.{end}")
}

/// The files of `folder` that `machine` holds, of the three that were lost.
fn held(machine: &Machine, folder: &str) -> Vec<&'static str> {
    let there = |stem: &&str| machine.text(&name(folder, stem)).is_some();
    THREE.into_iter().filter(there).collect()
}

fn three_files(machine: &Machine, folder: &str) {
    for stem in THREE {
        machine.write(&name(folder, stem), &session(stem, 1));
    }
}

fn save_session(machine: &Machine, name: &str) {
    let sessions = machine.app.sessions_dir().unwrap().to_path_buf();
    let name = SessionName::new(name).unwrap();
    machine
        .app
        .save_window_session(&sessions, name, false, 7)
        .unwrap();
}

/// What is in the folder at the poll after it was lost.
#[derive(Clone, Copy, Debug)]
enum Refilled {
    NoFolder,
    /// A disk that is not mounted, or a tool that makes the folder before it fills it.
    EmptyFolder,
    /// The user saved one file, which makes the folder again.
    OneNewFile,
}

#[rstest::rstest]
fn a_lost_folder_removes_no_file_elsewhere_and_comes_back(
    #[values(Refilled::NoFolder, Refilled::EmptyFolder, Refilled::OneNewFile)] now: Refilled,
    #[values("layouts", "sessions")] folder: &str,
    #[values(false, true)] restarted: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    three_files(&desk, folder);
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(held(&laptop, folder), THREE);
    std::fs::remove_dir_all(laptop.file(folder)).unwrap();
    match now {
        Refilled::NoFolder => {}
        Refilled::EmptyFolder => std::fs::create_dir(laptop.file(folder)).unwrap(),
        Refilled::OneNewFile if folder == "sessions" => save_session(&laptop, "new"),
        Refilled::OneNewFile => laptop.write("layouts/new.js", "export default 'new';"),
    }
    if restarted {
        restart(&mut laptop);
    }
    laptop.after(60);
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        assert_eq!(held(machine, folder), THREE);
        let new = machine.text(&name(folder, "new")).is_some();
        assert_eq!(new, matches!(now, Refilled::OneNewFile));
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// The user removes a session after the settings file was lost and before sync ran: the built-in
/// values that the session holds for a moment do not take the place of the recorded ones.
#[test]
fn a_session_removed_while_the_settings_are_lost_records_no_built_in_value() {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    three_files(&desk, "sessions");
    desk.edit("window-margin-size: 13\n");
    rounds(&mut [&mut desk, &mut laptop]);
    std::fs::remove_file(&laptop.config_file).unwrap();
    laptop.app.handle(Input::Reload).result.unwrap();
    let sessions = laptop.app.sessions_dir().unwrap().to_path_buf();
    laptop
        .app
        .delete_window_session(&sessions, &SessionName::new("a").unwrap(), false)
        .unwrap();
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        assert!(machine.config_text().contains("window-margin-size: 13"));
        assert_eq!(held(machine, "sessions"), ["b", "c"]);
    }
}

/// The settings file has an error at the start, the user removes a session and then the file. The
/// built-in values that the program held are no edit: the recorded settings come back.
#[test]
fn a_session_removed_beside_a_broken_file_records_no_built_in_value() {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    three_files(&desk, "sessions");
    desk.edit("window-margin-size: 13\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    start_with_a_broken_file(&mut laptop);
    let sessions = laptop.app.sessions_dir().unwrap().to_path_buf();
    laptop
        .app
        .delete_window_session(&sessions, &SessionName::new("a").unwrap(), false)
        .unwrap();
    std::fs::remove_file(&laptop.config_file).unwrap();
    laptop.app.handle(Input::Reload).result.unwrap();
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        assert_eq!(machine.app.config().window_margin_size, 13);
        assert_eq!(held(machine, "sessions"), ["b", "c"]);
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// Tessera knows that the user removed or renamed them, so they are not a lost folder.
#[rstest::rstest]
fn all_sessions_removed_or_renamed_in_tessera_stay_so(#[values(false, true)] renamed: bool) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    three_files(&desk, "sessions");
    rounds(&mut [&mut desk, &mut laptop]);
    let sessions = laptop.app.sessions_dir().unwrap().to_path_buf();
    for stem in THREE {
        let from = SessionName::new(stem).unwrap();
        if renamed {
            let to = SessionName::new(format!("{stem}2")).unwrap();
            laptop
                .app
                .rename_window_session(&sessions, &from, &to)
                .unwrap();
        } else {
            laptop
                .app
                .delete_window_session(&sessions, &from, false)
                .unwrap();
        }
    }
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        assert_eq!(held(machine, "sessions"), Vec::<&str>::new());
        for stem in THREE {
            let new = machine.text(&format!("sessions/{stem}2.json"));
            assert_eq!(new.is_some(), renamed);
        }
        assert_eq!(machine.page_error(), None);
    }
}

/// The names in `folder`, as the disk writes them.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// A rename that changes only upper and lower case. macOS and Windows find the file under both
/// names, and a crash can leave the laptop between the removal and the new file.
#[rstest::rstest]
fn a_rename_of_the_case_only_reaches_the_other_computer(#[values(false, true)] crashed: bool) {
    let (old, new) = ("layouts/grid.js", "layouts/Grid.js");
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let text = "export default 'grid';";
    desk.write(old, text);
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(laptop.text(old).is_some());
    std::fs::rename(desk.file(old), desk.file(new)).unwrap();
    desk.after(60);
    if crashed {
        std::fs::remove_file(laptop.file(old)).unwrap();
        restart(&mut laptop);
    }
    rounds(&mut [&mut laptop, &mut desk]);
    let (folder, new) = new.split_once('/').unwrap();
    let own = snapshot(dir.path(), &desk).parent().unwrap().join(folder);
    for held in [&desk.file(folder), &laptop.file(folder)] {
        assert_eq!(names(held), [new]);
        assert_eq!(std::fs::read_to_string(held.join(new)).unwrap(), text);
    }
    assert!(names(&own).contains(&new.to_owned()), "{:?}", names(&own));
    for machine in [&desk, &laptop] {
        assert_eq!(machine.conflicts(), serde_json::json!([]));
        assert_eq!(machine.page_error(), None);
    }
}

/// `Work` is no session name, so Tessera lists no such file, but the disk still finds it as `work`.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_session_file_with_other_letter_case_is_not_removed() {
    let old = "sessions/work.json";
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    desk.write(old, &session("work", 1));
    rounds(&mut [&mut desk, &mut laptop]);
    std::fs::rename(desk.file(old), desk.file("sessions/Work.json")).unwrap();
    rounds(&mut [&mut desk, &mut laptop]);
    for machine in [&desk, &laptop] {
        assert_eq!(machine.text(old), Some(session("work", 1)));
    }
}

/// Writes a complete snapshot of a Linux computer with `scripts`, each edited there.
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
fn plant(folder: &Path, generation: u64, scripts: &[(&str, Option<&str>)]) {
    let id = "0123456789abcdef0123456789abcdef";
    let dir = folder.join("Tessera/machines").join(id);
    std::fs::create_dir_all(dir.join("layouts")).unwrap();
    std::fs::write(dir.join("shared.yml"), "{}\n").unwrap();
    let mut files = serde_json::json!({ "shared.yml": FileDigest::of(b"{}\n") });
    let mut edits = serde_json::json!({});
    for (name, text) in scripts {
        edits[name] = serde_json::json!({ id: generation });
        if let Some(text) = text {
            std::fs::write(dir.join(name), text).unwrap();
            files[name] = serde_json::json!(FileDigest::of(text.as_bytes()));
        }
    }
    let manifest = serde_json::json!({
        "format": FORMAT, "machine": id, "label": "linux", "system": "Linux",
        "generation": generation, "base": {}, "written_at_unix": 0,
        "files": files, "edits": edits,
    });
    std::fs::write(dir.join("manifest.json"), manifest.to_string()).unwrap();
}

/// The two scripts of a Linux computer have one place here. The one without a place is named, is
/// never published as removed, and gets the place when the other one is gone.
#[cfg(any(target_os = "macos", windows))]
#[rstest::rstest]
#[case::removed_here(false)]
#[case::removed_on_linux(true)]
fn two_scripts_that_differ_in_case_are_both_kept(#[case] by_linux: bool) {
    const UPPER: &str = "layouts/Grid.js";
    const LOWER: &str = "layouts/grid.js";
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    // The test disk has one place for both files too, so they need the same text.
    let text = "export default 'both';";
    let mut laptop = Machine::new(f, "laptop", "");
    laptop.write("layouts/other.js", "export default 'other';");
    laptop.tick();
    plant(f, 50, &[(UPPER, Some(text)), (LOWER, Some(text))]);
    let published = |laptop: &Machine| -> Manifest {
        serde_json::from_slice(&std::fs::read(snapshot(f, laptop)).unwrap()).unwrap()
    };
    rounds(&mut [&mut laptop]);
    restart(&mut laptop);
    rounds(&mut [&mut laptop]);
    assert_eq!(names(&laptop.file("layouts")), ["Grid.js", "other.js"]);
    assert!(laptop.page_error().unwrap().ends_with("grid.js"));
    let all = published(&laptop);
    assert!(all.files.contains_key(UPPER) && all.files.contains_key(LOWER));
    let own = id(&laptop);
    let edited = all.edits.unwrap();
    assert!(
        ![UPPER, LOWER]
            .iter()
            .any(|name| edited[*name].contains_key(&own))
    );

    if by_linux {
        plant(f, 60, &[(UPPER, None), (LOWER, Some(text))]);
    } else {
        std::fs::remove_file(laptop.file(UPPER)).unwrap();
    }
    rounds(&mut [&mut laptop]);
    assert_eq!(names(&laptop.file("layouts")), ["grid.js", "other.js"]);
    assert_eq!(laptop.text(LOWER).as_deref(), Some(text));
    assert_eq!(laptop.page_error(), None);
    let left = published(&laptop).files;
    assert!(!left.contains_key(UPPER) && left.contains_key(LOWER));
}

/// Linux removes the script that has no place here: the other one stays.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_removed_script_does_not_take_the_one_with_the_same_name_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let text = "export default 'both';";
    let mut laptop = Machine::new(f, "laptop", "");
    laptop.tick();
    plant(
        f,
        50,
        &[
            ("layouts/Grid.js", Some(text)),
            ("layouts/grid.js", Some(text)),
        ],
    );
    rounds(&mut [&mut laptop]);
    plant(
        f,
        60,
        &[("layouts/Grid.js", Some(text)), ("layouts/grid.js", None)],
    );
    rounds(&mut [&mut laptop]);
    assert_eq!(names(&laptop.file("layouts")), ["Grid.js"]);
    assert_eq!(laptop.page_error(), None);
}

/// The laptop shows `Grid.js` and has no place for `grid.js`. Its folder is emptied, for example by a
/// disk that is not mounted: the script comes back and is removed nowhere.
#[cfg(any(target_os = "macos", windows))]
#[rstest::rstest]
fn an_emptied_folder_with_a_script_without_a_place_comes_back(
    #[values(false, true)] folder_gone: bool,
) {
    let (upper, lower) = ("layouts/Grid.js", "layouts/grid.js");
    let text = "export default 'both';";
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut laptop = Machine::new(f, "laptop", "");
    laptop.tick();
    plant(f, 50, &[(upper, Some(text)), (lower, Some(text))]);
    rounds(&mut [&mut laptop]);
    assert_eq!(names(&laptop.file("layouts")), ["Grid.js"]);

    std::fs::remove_dir_all(laptop.file("layouts")).unwrap();
    if !folder_gone {
        std::fs::create_dir(laptop.file("layouts")).unwrap();
    }
    rounds(&mut [&mut laptop]);
    assert_eq!(names(&laptop.file("layouts")), ["Grid.js"]);
    assert_eq!(laptop.text(upper).as_deref(), Some(text));
    let own = std::fs::read(snapshot(f, &laptop)).unwrap();
    let own: Manifest = serde_json::from_slice(&own).unwrap();
    assert!(own.files.contains_key(upper) && own.files.contains_key(lower));
    assert_eq!(laptop.conflicts(), serde_json::json!([]));
}

/// The only file of a folder is gone from the laptop, and nobody knows whether the user removed it:
/// the desk keeps the text and both ask. The answer of either one reaches the other.
#[rstest::rstest]
fn the_only_file_of_a_folder_is_not_lost_everywhere(
    #[values("layouts/a.js", "sessions/a.json")] name: &str,
    #[values(false, true)] written_by_desk: bool,
    #[values(false, true)] desk_answers: bool,
    #[values(false, true)] keep: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let text = session("a", 1);
    if written_by_desk { &desk } else { &laptop }.write(name, &text);
    rounds(&mut [&mut desk, &mut laptop]);
    std::fs::remove_file(laptop.file(name)).unwrap();
    laptop.after(60);
    restart(&mut laptop);
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(desk.text(name).as_deref(), Some(text.as_str()));
    assert_eq!(laptop.text(name), None);
    for machine in [&desk, &laptop] {
        assert_eq!(machine.conflicts()[0]["key"], name);
    }

    let answers = if desk_answers { &mut desk } else { &mut laptop };
    super::losses::resolve(answers, name, keep != desk_answers);
    rounds(&mut [&mut laptop, &mut desk]);
    for machine in [&desk, &laptop] {
        assert_eq!(machine.text(name), keep.then(|| text.clone()));
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// A new name for the only file is no loss.
#[test]
fn a_rename_of_the_only_script_asks_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    laptop.write("layouts/a.js", "export default 'a';");
    rounds(&mut [&mut laptop, &mut desk]);
    std::fs::rename(laptop.file("layouts/a.js"), laptop.file("layouts/b.js")).unwrap();
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(names(&desk.file("layouts")), ["b.js"]);
    for machine in [&desk, &laptop] {
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// The shared folder of a Mac holds one of two scripts of a Linux computer, and which one can
/// change. Everything else arrives, the page names the one that is not there, and the Mac never
/// says that it was removed.
#[cfg(any(target_os = "macos", windows))]
#[test]
fn a_snapshot_with_two_names_that_differ_in_case_is_not_waited_for() {
    let (upper, lower) = ("layouts/Grid.js", "layouts/grid.js");
    let (big, small) = (
        Some("export default 'upper';"),
        Some("export default 'lower';"),
    );
    let other = "layouts/other.js";
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut laptop = Machine::new(f, "laptop", "");
    laptop.tick();
    // The last one written has the place.
    plant(f, 50, &[(other, big), (upper, big), (lower, small)]);
    rounds(&mut [&mut laptop]);
    assert_eq!(laptop.app.sync_report()["waiting"], serde_json::json!([]));
    assert_eq!(laptop.text(other).as_deref(), big);
    assert_eq!(laptop.text(lower).as_deref(), small);
    let error = laptop.page_error().unwrap();
    assert!(error.contains("upper or lower case"), "{error}");
    assert!(error.ends_with(upper), "{error}");

    plant(f, 60, &[(other, small), (lower, small), (upper, big)]);
    rounds(&mut [&mut laptop]);
    assert_eq!(laptop.text(other).as_deref(), small);
    assert_eq!(laptop.text(lower).as_deref(), small);
    let own = std::fs::read(snapshot(f, &laptop)).unwrap();
    let own: Manifest = serde_json::from_slice(&own).unwrap();
    let me = id(&laptop);
    let edits = own.edits.unwrap();
    for name in [upper, lower] {
        assert!(own.files.contains_key(name), "{name} is not removed");
        assert!(
            !edits[name].contains_key(&me),
            "{name} is no edit of the Mac"
        );
    }
    let settled = published(f);
    rounds(&mut [&mut laptop]);
    assert_eq!(published(f), settled);
}

/// Linux keeps two names that differ only in upper and lower case. While the cloud program still
/// brings the files, the old text of `grid.js` can be the new text of `Grid.js`: the snapshot is
/// waited for, and the page names no script without a place.
#[cfg(target_os = "linux")]
#[test]
fn a_file_on_its_way_is_not_taken_for_one_without_a_place() {
    let (upper, lower) = ("layouts/Grid.js", "layouts/grid.js");
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut laptop = Machine::new(f, "laptop", "");
    laptop.tick();
    plant(f, 50, &[(lower, Some("x"))]);
    rounds(&mut [&mut laptop]);
    assert_eq!(laptop.text(lower).as_deref(), Some("x"));

    plant(f, 60, &[(upper, Some("x")), (lower, Some("y"))]);
    let theirs = f.join("Tessera/machines/0123456789abcdef0123456789abcdef");
    std::fs::write(theirs.join(lower), "x").unwrap();
    laptop.after(60);
    assert_eq!(laptop.page_error(), None);
    assert_eq!(laptop.text(upper), None);

    std::fs::write(theirs.join(lower), "y").unwrap();
    rounds(&mut [&mut laptop]);
    assert_eq!(laptop.text(upper).as_deref(), Some("x"));
    assert_eq!(laptop.text(lower).as_deref(), Some("y"));
    assert_eq!(laptop.page_error(), None);
}

/// A computer without the scripts or the sessions folder has nothing to bring back.
#[rstest::rstest]
fn a_poll_without_a_change_writes_no_record(#[values(0, 1, 2)] folders: usize) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    for folder in &["layouts", "sessions"][..folders] {
        std::fs::create_dir_all(laptop.file(folder)).unwrap();
    }
    rounds(&mut [&mut desk, &mut laptop]);
    let record = sync_dir(laptop.state.path()).join("base/snapshot.json");
    // A write replaces the file, so a mark in it does not stay.
    let mut marked = std::fs::read_to_string(&record).unwrap();
    marked.push('\n');
    std::fs::write(&record, &marked).unwrap();
    laptop.after(60);
    assert_eq!(std::fs::read_to_string(&record).unwrap(), marked);
}

/// What the user or the computer does between a restore that stops and the next one.
#[cfg(unix)]
#[derive(Clone, Copy, Debug, PartialEq)]
enum Meanwhile {
    Nothing,
    Restarts,
    /// The folder cannot be read at one poll.
    Unreadable,
    /// The user changes a file that is back.
    Edits,
}

/// The restore of a lost folder stops before any of its writes, or after the last one, because the
/// disk is full or the computer stops: the files that are not back yet were not removed.
#[cfg(unix)]
#[rstest::rstest]
fn a_restore_that_stops_removes_no_file(
    #[values("layouts", "sessions")] folder: &str,
    #[values(1, 2, 3)] files: usize,
    #[values(0, 1, 2, 3)] written: usize,
    #[values(
        Meanwhile::Nothing,
        Meanwhile::Restarts,
        Meanwhile::Unreadable,
        Meanwhile::Edits
    )]
    meanwhile: Meanwhile,
) {
    use std::os::unix::fs::PermissionsExt;
    if written > files || (written == 0 && meanwhile == Meanwhile::Edits) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let stems = &THREE[..files];
    for stem in stems {
        desk.write(&name(folder, stem), &session(stem, 1));
    }
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(held(&laptop, folder), stems);

    // Nothing can be written in the folder, so the restore stops at its first write.
    let at = laptop.file(folder);
    let allow = |mode| {
        std::fs::set_permissions(&at, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    std::fs::remove_dir_all(&at).unwrap();
    if files > 1 {
        std::fs::create_dir(&at).unwrap();
        allow(0o555);
        laptop.after(60);
        allow(0o755);
    } else {
        // An empty folder of one file is not known to be lost; one that is gone is.
        let parent = at.parent().unwrap().to_owned();
        let set = |mode| {
            std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        set(0o555);
        laptop.after(60);
        set(0o755);
        std::fs::create_dir(&at).unwrap();
    }
    assert_eq!(held(&laptop, folder), [""; 0], "the restore stopped");
    // The files that were back when it stopped.
    for stem in &stems[..written] {
        laptop.write(&name(folder, stem), &session(stem, 1));
    }

    match meanwhile {
        Meanwhile::Nothing => {}
        Meanwhile::Restarts => restart(&mut laptop),
        Meanwhile::Unreadable => {
            allow(0o000);
            laptop.after(60);
            allow(0o755);
        }
        Meanwhile::Edits => laptop.write(&name(folder, "a"), &session("a", 2)),
    }
    laptop.after(60);
    rounds(&mut [&mut laptop, &mut desk]);
    let first = if meanwhile == Meanwhile::Edits { 2 } else { 1 };
    for machine in [&desk, &laptop] {
        assert_eq!(held(machine, folder), stems);
        assert_eq!(
            machine.text(&name(folder, "a")),
            Some(session("a", first)),
            "an edit is not replaced by the recorded text"
        );
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }

    // The restore ended: a file that the user removes now is removed.
    if files == 3 {
        std::fs::remove_file(laptop.file(&name(folder, "b"))).unwrap();
        rounds(&mut [&mut laptop, &mut desk]);
        assert_eq!(held(&desk, folder), ["a", "c"]);
    }
}

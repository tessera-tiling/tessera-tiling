// SPDX-License-Identifier: Elastic-2.0
//! Folder sync on the controller: export after a save, poll, import, merge,
//! conflict records and incomplete snapshots, on an injected clock.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_app_test_support::assert_eq;
use tessera_backend_test_support::FakeClock;
use tessera_config::sync_state::{SyncSettings, SyncState};
use tessera_core::saved_session::SessionName;
use tessera_core::sync::snapshot::{FORMAT, FileDigest, Manifest};
use tessera_pro::preferences::sync::{SECTION, state};
use tessera_pro::preferences::sync_pane::SyncChange;
use tessera_ui::PreferencesChange;
use tessera_ui::extension::contributed_change;

use crate::session::licensed_session_with_config;

mod format_1;
mod losses;
mod lost_files;
mod mixed_versions;
mod older_folder;
mod own_snapshot;
mod records;
mod refused_names;

struct Machine {
    _config: tempfile::TempDir,
    config_file: PathBuf,
    state: tempfile::TempDir,
    app: App,
    clock: FakeClock,
}

impl Machine {
    fn new(folder: &Path, label: &str, extra: &str) -> Self {
        let state = tempfile::tempdir().unwrap();
        SyncState::open(&sync_dir(state.path()))
            .unwrap()
            .save_settings(&SyncSettings {
                folder: Some(folder.to_path_buf()),
                machine_label: label.to_owned(),
                enabled: true,
            })
            .unwrap();
        let (config, mut app) = licensed_session_with_config(extra);
        let clock = FakeClock::new();
        app.set_clock(Box::new(clock.clone()));
        app.open_sync(Some(sync_dir(state.path())));
        Self {
            config_file: config.path().join("tessera.yml"),
            _config: config,
            state,
            app,
            clock,
        }
    }

    fn tick(&mut self) {
        self.app.handle(Input::Tick).result.unwrap();
    }

    fn after(&mut self, seconds: u64) {
        self.clock.advance(Duration::from_secs(seconds));
        self.tick();
    }

    fn edit(&mut self, text: &str) {
        std::fs::write(&self.config_file, format!("layouts:\n  - tall\n{text}")).unwrap();
        self.app.handle(Input::Reload).result.unwrap();
        // The reload makes the sync deadline due at once; the daemon wakes.
        self.tick();
    }

    /// The synced file `name` (`layouts/…` or `sessions/…`) of this machine.
    fn file(&self, name: &str) -> PathBuf {
        self.config_file.parent().unwrap().join(name)
    }

    fn write(&self, name: &str, text: &str) {
        let file = self.file(name);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    fn text(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.file(name)).ok()
    }

    fn conflicts(&self) -> serde_json::Value {
        self.app.sync_report()["conflicts"].clone()
    }

    fn answer_key(&self, name: &str) -> String {
        state(&preferences_model(&self.app))
            .conflicts
            .iter()
            .find(|conflict| conflict.key == name)
            .unwrap()
            .answer_key
            .clone()
    }

    fn page_error(&self) -> Option<String> {
        state(&preferences_model(&self.app)).last_error
    }

    /// What the page says came back.
    fn restored(&self) -> Vec<String> {
        state(&preferences_model(&self.app)).restored
    }

    fn config_text(&self) -> String {
        std::fs::read_to_string(&self.config_file).unwrap()
    }

    fn conflict(&self, name: &str) -> serde_json::Value {
        let file = sync_dir(self.state.path()).join("conflicts").join(name);
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }
}

fn sync_dir(state: &Path) -> PathBuf {
    state.join("sync")
}

/// Two computers that met.
fn pair(folder: &Path) -> (Machine, Machine) {
    let mut desk = Machine::new(folder, "desk", "");
    let mut laptop = Machine::new(folder, "laptop", "");
    desk.tick();
    laptop.tick();
    (desk, laptop)
}

/// Starts the session of `machine` again on the files it has.
fn restart(machine: &mut Machine) {
    let dir = sync_dir(machine.state.path());
    machine.app.handle(Input::Reload).result.unwrap();
    machine.app.open_sync(Some(dir));
}

/// The generation of every manifest published under `folder`, by label.
fn published(folder: &Path) -> Vec<(String, u64)> {
    let Ok(entries) = std::fs::read_dir(folder.join("Tessera").join("machines")) else {
        return Vec::new();
    };
    let mut out: Vec<(String, u64)> = entries
        .filter_map(|entry| std::fs::read(entry.ok()?.path().join("manifest.json")).ok())
        .filter_map(|bytes| serde_json::from_slice::<Manifest>(&bytes).ok())
        .map(|manifest| (manifest.label, manifest.generation))
        .collect();
    out.sort();
    out
}

#[test]
fn a_saved_change_is_exported_after_five_seconds_and_another_machine_takes_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    assert_eq!(published(folder.path()), vec![("laptop".to_owned(), 1)]);
    desk.tick();
    assert_eq!(
        published(folder.path()),
        vec![("desk".to_owned(), 2), ("laptop".to_owned(), 1)],
        "both computers introduce themselves"
    );
    assert!(laptop.app.sync_report()["last_export"].is_u64());
    assert!(laptop.app.sync_report()["last_import"].is_null());
    assert!(desk.app.sync_report()["last_import"].is_u64());
    assert!(desk.app.sync_report()["last_export"].is_u64());

    laptop
        .app
        .handle(Input::Preferences(PreferencesChange::SetFocusFollowsMouse(
            true,
        )))
        .result
        .unwrap();
    laptop.tick();
    laptop.after(4);
    assert_eq!(
        published(folder.path()),
        vec![("desk".to_owned(), 2), ("laptop".to_owned(), 1)],
        "the export waits five seconds after the save"
    );
    laptop.after(1);
    assert_eq!(
        published(folder.path()),
        vec![("desk".to_owned(), 2), ("laptop".to_owned(), 2)]
    );

    // A conflicted copy a sync client left beside the snapshot is not part of it.
    let laptop_dir = folder.path().join("Tessera/machines").join(id(&laptop));
    std::fs::write(
        laptop_dir.join("shared (conflicted copy).yml"),
        "focus-follows-mouse: [",
    )
    .unwrap();

    desk.after(59);
    assert!(!desk.config_text().contains("focus-follows-mouse: true"));
    desk.after(1);
    assert!(
        desk.config_text().contains("focus-follows-mouse: true"),
        "the poll every 60 s imported the change:\n{}",
        desk.config_text()
    );
    assert_eq!(desk.app.sync_report()["conflicts"], serde_json::json!([]));
}

#[test]
fn a_key_both_machines_changed_is_kept_and_recorded_with_the_other_label_and_generation() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();

    desk.edit("hud-duration-ms: 2500\n");
    assert_eq!(
        published(folder.path()),
        vec![("desk".to_owned(), 3), ("laptop".to_owned(), 1)],
        "the tick after the reload polled and exported"
    );
    laptop.edit("hud-duration-ms: 1500\n");

    assert!(laptop.config_text().contains("hud-duration-ms: 1500"));
    let record = laptop.conflict("hud-duration-ms.json");
    assert_eq!(record["key"], "hud-duration-ms");
    assert_eq!(record["label"], "desk");
    assert_eq!(record["generation"], 3);
    assert_ne!(record["local"], record["remote"]);
    assert_eq!(
        laptop.app.sync_report()["conflicts"][0]["key"],
        "hud-duration-ms"
    );
}

#[test]
fn an_incomplete_snapshot_is_skipped_and_waits_for_the_sync_client_after_three_polls() {
    let folder = tempfile::tempdir().unwrap();
    let other = "0123456789abcdef0123456789abcdef";
    let dir = folder.path().join("Tessera").join("machines").join(other);
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = Manifest {
        format: FORMAT,
        system: None,
        before_update: std::collections::BTreeMap::new(),
        open: Vec::new(),
        unsure: Vec::new(),
        history: std::collections::BTreeMap::new(),
        included: std::collections::BTreeMap::new(),
        machine: other.to_owned(),
        label: "phone".to_owned(),
        generation: 9,
        base: Default::default(),
        written_at_unix: 0,
        files: [(
            "shared.yml".to_owned(),
            FileDigest::of(b"hud-duration-ms: 900\n"),
        )]
        .into(),
        edits: None,
    };
    std::fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .unwrap();
    std::fs::write(dir.join("shared.yml"), "hud-duration-ms: 9").unwrap();

    let mut desk = Machine::new(folder.path(), "desk", "");
    desk.tick();
    desk.after(60);
    assert_eq!(desk.app.sync_report()["incomplete"][other], 2);
    assert_eq!(desk.app.sync_report()["waiting"], serde_json::json!([]));
    desk.after(30);
    assert_eq!(desk.app.sync_report()["incomplete"][other], 2);
    desk.after(30);
    assert_eq!(
        desk.app.sync_report()["waiting"],
        serde_json::json!([other])
    );
    assert!(!desk.config_text().contains("hud-duration-ms"));

    std::fs::write(dir.join("shared.yml"), "hud-duration-ms: 900\n").unwrap();
    desk.after(60);
    assert!(desk.config_text().contains("hud-duration-ms: 900"));
    assert_eq!(desk.app.sync_report()["waiting"], serde_json::json!([]));
}

/// The laptop turns focus-follows-mouse on and exports it before it reads the desk.
fn focus_on(machine: &mut Machine) {
    machine
        .app
        .handle(Input::Preferences(PreferencesChange::SetFocusFollowsMouse(
            true,
        )))
        .result
        .unwrap();
    machine.tick();
    machine.after(5);
}

#[test]
fn two_machines_that_each_changed_a_different_setting_end_with_both_changes() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();

    desk.edit("hud-duration-ms: 2500\n");
    focus_on(&mut laptop);
    assert_eq!(
        published(folder.path()),
        vec![("desk".to_owned(), 3), ("laptop".to_owned(), 2)],
        "each machine exported its own change without the other's"
    );

    for _ in 0..2 {
        laptop.after(60);
        desk.after(60);
    }
    for (name, machine) in [("laptop", &laptop), ("desk", &desk)] {
        let text = machine.config_text();
        assert!(
            text.contains("focus-follows-mouse: true") && text.contains("hud-duration-ms: 2500"),
            "{name} lost a change:\n{text}"
        );
        assert_eq!(
            machine.app.sync_report()["conflicts"],
            serde_json::json!([])
        );
    }
}

#[test]
fn the_same_setting_exported_by_both_machines_stays_and_is_a_conflict_on_both() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();

    let machines = folder.path().join("Tessera").join("machines");
    let away = folder.path().join("away");
    desk.edit("hud-duration-ms: 2500\n");
    // The desk's snapshot reaches the laptop only after the laptop exported its own.
    let desk_id = desk.app.sync_report()["machine"]
        .as_str()
        .unwrap()
        .to_owned();
    std::fs::rename(machines.join(&desk_id), &away).unwrap();
    laptop.edit("hud-duration-ms: 1500\n");
    std::fs::rename(&away, machines.join(&desk_id)).unwrap();

    for _ in 0..3 {
        laptop.after(60);
        desk.after(60);
    }
    for (machine, own, other) in [(&laptop, 1500, 2500), (&desk, 2500, 1500)] {
        assert!(
            machine
                .config_text()
                .contains(&format!("hud-duration-ms: {own}"))
        );
        let conflicts = machine.app.sync_report()["conflicts"].clone();
        assert_eq!(conflicts.as_array().map(Vec::len), Some(1), "{conflicts}");
        assert_eq!(conflicts[0]["local"], own);
        assert_eq!(conflicts[0]["remote"], other);
    }
    assert_eq!(
        published(folder.path()),
        vec![("desk".to_owned(), 3), ("laptop".to_owned(), 2)],
        "a conflict publishes nothing by itself"
    );
}

#[rstest::rstest]
#[case::keep_the_local_value(false, 1500)]
#[case::take_the_other_value(true, 2500)]
fn a_conflict_settled_on_one_machine_is_settled_on_the_other(
    #[case] take_remote: bool,
    #[case] settled: u64,
) {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();
    desk.edit("hud-duration-ms: 2500\n");
    laptop.edit("hud-duration-ms: 1500\n");
    desk.after(60);
    for machine in [&laptop, &desk] {
        assert_eq!(
            machine.app.sync_report()["conflicts"][0]["key"],
            "hud-duration-ms"
        );
    }

    laptop
        .app
        .handle(Input::Preferences(contributed_change(
            SECTION,
            &SyncChange::Resolve {
                key: laptop.answer_key("hud-duration-ms"),
                take_remote,
            },
            false,
        )))
        .result
        .unwrap();
    desk.after(60);

    for machine in [&laptop, &desk] {
        assert!(
            machine
                .config_text()
                .contains(&format!("hud-duration-ms: {settled}"))
        );
        assert_eq!(
            machine.app.sync_report()["conflicts"],
            serde_json::json!([])
        );
    }
}

/// A version before the field `edits` wrote the snapshot of the desk.
#[test]
fn a_setting_changed_on_one_machine_then_on_the_other_follows_the_last_change() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();

    laptop.edit("hud-duration-ms: 1500\n");
    desk.after(60);
    assert!(desk.config_text().contains("hud-duration-ms: 1500"));
    desk.edit("hud-duration-ms: 2500\n");
    laptop.after(60);
    assert!(laptop.config_text().contains("hud-duration-ms: 2500"));
    // Back to the value the laptop published before.
    laptop.edit("hud-duration-ms: 1500\n");
    desk.after(60);
    assert!(desk.config_text().contains("hud-duration-ms: 1500"));
    // Back to the default, which removes the key.
    laptop.edit("");
    desk.after(60);
    assert!(!desk.config_text().contains("hud-duration-ms"));
    for machine in [&laptop, &desk] {
        assert_eq!(
            machine.app.sync_report()["conflicts"],
            serde_json::json!([])
        );
    }
}

#[test]
fn three_machines_with_one_edit_each_end_with_the_three_edits_and_stop_publishing() {
    let folder = tempfile::tempdir().unwrap();
    let mut machines =
        ["laptop", "desk", "tower"].map(|label| Machine::new(folder.path(), label, ""));
    for machine in &mut machines {
        machine.tick();
    }
    let edits = [
        "hud-duration-ms: 2500",
        "window-margin-size: 9",
        "focus-follows-mouse: true",
    ];
    // Each exports its own edit before any of them reads another.
    let shared = folder.path().join("Tessera").join("machines");
    let away = folder.path().join("away");
    std::fs::create_dir(&away).unwrap();
    for (machine, edit) in machines.iter_mut().zip(edits) {
        machine.edit(&format!("{edit}\n"));
        let id = machine.app.sync_report()["machine"]
            .as_str()
            .unwrap()
            .to_owned();
        std::fs::rename(shared.join(&id), away.join(&id)).unwrap();
    }
    for entry in std::fs::read_dir(&away).unwrap() {
        let entry = entry.unwrap();
        std::fs::rename(entry.path(), shared.join(entry.file_name())).unwrap();
    }

    let mut generations = Vec::new();
    for _ in 0..5 {
        for machine in &mut machines {
            machine.after(60);
        }
        generations.push(published(folder.path()));
    }
    for machine in &machines {
        let text = machine.config_text();
        for edit in edits {
            assert!(text.contains(edit), "{edit} is lost:\n{text}");
        }
        assert_eq!(
            machine.app.sync_report()["conflicts"],
            serde_json::json!([])
        );
    }
    assert_eq!(generations[2], generations[4], "{generations:?}");
}

/// Copies the snapshot `machine` published in `from` to the folder of another machine,
/// as a sync client does.
fn deliver(machine: &Machine, from: &Path, to: &Path) {
    let id = machine.app.sync_report()["machine"]
        .as_str()
        .unwrap()
        .to_owned();
    let own = Path::new("Tessera").join("machines").join(id);
    for dir in [own.clone(), own.join("layouts")] {
        let Ok(entries) = std::fs::read_dir(from.join(&dir)) else {
            continue;
        };
        std::fs::create_dir_all(to.join(&dir)).unwrap();
        for entry in entries.map(Result::unwrap) {
            if entry.file_type().unwrap().is_file() {
                std::fs::copy(entry.path(), to.join(&dir).join(entry.file_name())).unwrap();
            }
        }
    }
}

/// Each setting has one machine that edits it, so no order of edits, deliveries and polls
/// may lose a value or list a conflict. The 40 seeds run in parts, side by side.
#[rstest::rstest]
#[case::two_machines(2, false)]
#[case::three_machines(3, false)]
#[case::first_sync_with_mixed_versions(3, true)]
fn no_order_of_edits_deliveries_and_polls_loses_an_edit(
    #[case] count: usize,
    #[case] first: bool,
    #[values(0, 1, 2, 3, 4)] part: u64,
) {
    const KEYS: [&str; 3] = [
        "hud-duration-ms",
        "window-margin-size",
        "window-minimum-width",
    ];
    for seed in part * 8 + 1..=part * 8 + 8 {
        let folders: Vec<_> = (0..count).map(|_| tempfile::tempdir().unwrap()).collect();
        let mut machines: Vec<Machine> = KEYS
            .iter()
            .zip(&folders)
            .map(|(label, folder)| Machine::new(folder.path(), label, ""))
            .collect();
        // Start together, or let each first poll race delivery.
        if !first {
            machines[0].tick();
            for to in 1..count {
                deliver(&machines[0], folders[0].path(), folders[to].path());
                machines[to].tick();
            }
        }
        let mut state = seed;
        let mut roll = |sides: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(state >> 33).unwrap() % sides
        };
        let mut want = [None::<usize>; 3];
        for _ in 0..40 {
            let index = roll(count);
            match roll(3) {
                0 => machines[index].after(60),
                1 => {
                    let to = (index + 1 + roll(count - 1)) % count;
                    deliver(&machines[index], folders[index].path(), folders[to].path());
                    let file = snapshot(folders[to].path(), &machines[index]);
                    if first && file.exists() && roll(2) == 0 {
                        set_format(&file, 1);
                    }
                }
                _ => {
                    // Few values, so an edit often goes back to an earlier one.
                    want[index] = [None, Some(11), Some(12)][roll(3)];
                    let text = machines[index].config_text();
                    let others = text.lines().filter(|line| {
                        KEYS.iter()
                            .enumerate()
                            .any(|(at, key)| at != index && line.starts_with(key))
                    });
                    let own = want[index].map(|value| format!("{}: {value}", KEYS[index]));
                    let lines: Vec<String> = others.map(str::to_owned).chain(own).collect();
                    machines[index].edit(&format!("{}\n", lines.join("\n")));
                }
            }
        }
        for _ in 0..6 {
            for index in 0..count {
                machines[index].after(60);
                for to in (0..count).filter(|to| *to != index) {
                    deliver(&machines[index], folders[index].path(), folders[to].path());
                }
            }
        }
        for machine in &machines {
            let text = machine.config_text();
            for (key, value) in KEYS.iter().zip(want) {
                // An explicit 0 is the default, like an absent key.
                let held = text
                    .lines()
                    .find_map(|line| line.strip_prefix(&format!("{key}: ")))
                    .filter(|held| *held != "0");
                assert_eq!(
                    held.map(str::to_owned),
                    value.map(|value| value.to_string()),
                    "seed {seed}, {key}:\n{text}"
                );
            }
            assert_eq!(
                machine.app.sync_report()["conflicts"],
                serde_json::json!([]),
                "seed {seed}"
            );
        }
    }
}

#[test]
fn a_base_file_of_the_version_before_is_read_and_changes_no_setting() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "hud-duration-ms: 1500\n");
    let mut desk = Machine::new(folder.path(), "desk", "hud-duration-ms: 1500\n");
    laptop.tick();
    desk.tick();
    for machine in [&laptop, &desk] {
        just_updated(folder.path(), machine);
    }
    let before = (laptop.config_text(), desk.config_text());
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!((laptop.config_text(), desk.config_text()), before);
    let stable = published(folder.path());
    assert_eq!(stable.len(), 2);
    rounds(&mut [&mut laptop, &mut desk]);
    assert_eq!(published(folder.path()), stable);
    desk.edit("hud-duration-ms: 2500\n");
    laptop.after(60);
    assert!(laptop.config_text().contains("hud-duration-ms: 2500"));
}

/// The file of another machine that is over its limit: the manifest, a file whose manifest
/// hides its size and a file whose manifest states it.
#[rstest::rstest]
#[case::manifest("manifest.json", None)]
#[case::hidden_size("shared.yml", Some(1))]
#[case::stated_size("shared.yml", Some(64 * 1024 * 1024))]
fn a_file_over_its_limit_is_named_and_stops_only_its_own_snapshot(
    #[case] path: &str,
    #[case] stated: Option<u64>,
) {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "hud-duration-ms: 2500\n");
    laptop.tick();
    let phone = "0123456789abcdef0123456789abcdef";
    let dir = folder.path().join("Tessera").join("machines").join(phone);
    std::fs::create_dir_all(&dir).unwrap();
    if let Some(size) = stated {
        let manifest = Manifest {
            format: FORMAT,
            system: None,
            before_update: std::collections::BTreeMap::new(),
            open: Vec::new(),
            unsure: Vec::new(),
            history: std::collections::BTreeMap::new(),
            included: std::collections::BTreeMap::new(),
            machine: phone.to_owned(),
            label: "phone".to_owned(),
            generation: 9,
            base: Default::default(),
            written_at_unix: 0,
            files: [(
                "shared.yml".to_owned(),
                FileDigest {
                    size,
                    ..FileDigest::of(b"")
                },
            )]
            .into(),
            edits: None,
        };
        let bytes = serde_json::to_vec(&manifest).unwrap();
        std::fs::write(dir.join("manifest.json"), bytes).unwrap();
    }
    std::fs::File::create(dir.join(path))
        .unwrap()
        .set_len(64 * 1024 * 1024)
        .unwrap();
    let mut desk = Machine::new(folder.path(), "desk", "focus-follows-mouse: true\n");

    desk.tick();

    let shown = state(&preferences_model(&desk.app)).last_error;
    let name = format!("Tessera/machines/{phone}/{path}");
    assert!(
        shown.as_ref().is_some_and(|text| text.ends_with(&name)),
        "{shown:?} names {name}"
    );
    let report = desk.app.sync_report();
    assert!(
        report["last_error"]
            .as_str()
            .is_some_and(|text| text.contains(&name)),
        "{report}"
    );
    assert!(
        desk.config_text().contains("hud-duration-ms: 2500"),
        "the laptop is still read:\n{}",
        desk.config_text()
    );
    assert!(
        published(folder.path())
            .iter()
            .any(|(label, _)| label == "desk"),
        "the desk still publishes"
    );

    std::fs::remove_dir_all(&dir).unwrap();
    desk.after(60);
    assert_eq!(state(&preferences_model(&desk.app)).last_error, None);
}

fn session(name: &str, saved_at: u64) -> String {
    format!(r#"{{"version":1,"name":"{name}","saved_at_unix":{saved_at},"entries":[]}}"#)
}

#[test]
fn a_session_saved_on_one_machine_reaches_the_other() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();
    let dir = desk.app.sessions_dir().unwrap().to_path_buf();
    let work = SessionName::new("work").unwrap();

    desk.app.save_window_session(&dir, work, false, 7).unwrap();
    desk.after(60);
    laptop.after(60);

    let saved = desk.text("sessions/work.json");
    assert!(saved.is_some());
    assert_eq!(laptop.text("sessions/work.json"), saved);
}

/// A synced file of each folder, with three contents.
#[rstest::rstest]
#[case::session("sessions/work.json", [1, 2, 3].map(|at| session("work", at)))]
#[case::layout("layouts/grid.js", ["a", "b", "c"].map(|name| format!("export default '{name}';")))]
fn a_file_of_each_synced_folder_follows_its_edits(
    #[case] name: &str,
    #[case] contents: [String; 3],
) {
    let [first, second, third] = contents;
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    desk.write(name, &first);
    // The removal of the only file of a folder is asked about.
    let other = if name.starts_with("sessions/") {
        "sessions/other.json"
    } else {
        "layouts/other.js"
    };
    desk.write(other, &session("other", 1));
    desk.tick();
    laptop.tick();
    assert_eq!(laptop.text(name), Some(first));

    // Both change it before they sync: each keeps its own, until one answers.
    desk.write(name, &second);
    laptop.write(name, &third);
    for _ in 0..2 {
        desk.after(60);
        laptop.after(60);
    }
    for (machine, own, other) in [(&desk, &second, &third), (&laptop, &third, &second)] {
        assert_eq!(machine.text(name).as_ref(), Some(own));
        let conflicts = machine.conflicts();
        assert_eq!(conflicts.as_array().map(Vec::len), Some(1), "{conflicts}");
        assert_eq!(conflicts[0]["key"], name);
        assert_eq!(conflicts[0]["remote"], **other);
    }
    let answer = SyncChange::Resolve {
        key: laptop.answer_key(name),
        take_remote: true,
    };
    laptop
        .app
        .handle(Input::Preferences(contributed_change(
            SECTION, &answer, false,
        )))
        .result
        .unwrap();
    desk.after(60);
    for machine in [&desk, &laptop] {
        assert_eq!(machine.text(name).as_ref(), Some(&second));
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }

    std::fs::remove_file(desk.file(name)).unwrap();
    desk.after(60);
    laptop.after(60);
    assert_eq!(laptop.text(name), None);
}

#[test]
fn a_file_that_is_not_a_session_is_named_and_replaces_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    let good = session("work", 1);
    desk.write("sessions/work.json", &good);
    desk.tick();
    laptop.tick();

    desk.write("sessions/work.json", "{");
    desk.write("sessions/newer.json", r#"{"version":999}"#);
    desk.edit("hud-duration-ms: 2500\n");
    laptop.after(60);

    assert!(laptop.config_text().contains("hud-duration-ms: 2500"));
    assert_eq!(laptop.text("sessions/work.json"), Some(good.clone()));
    assert_eq!(laptop.text("sessions/newer.json"), None);
    assert_eq!(laptop.conflicts(), serde_json::json!([]));
    let id = desk.app.sync_report()["machine"]
        .as_str()
        .unwrap()
        .to_owned();
    for _ in 0..2 {
        let shown = laptop.page_error();
        assert!(
            shown
                .as_ref()
                .is_some_and(|text| text.contains(&id) && text.contains("sessions/")),
            "{shown:?}"
        );
        laptop.after(60);
    }
    desk.after(60);
    assert_eq!(desk.text("sessions/work.json").as_deref(), Some("{"));

    desk.write("sessions/work.json", &session("work", 2));
    std::fs::remove_file(desk.file("sessions/newer.json")).unwrap();
    desk.after(60);
    laptop.after(60);
    assert_eq!(laptop.text("sessions/work.json"), Some(session("work", 2)));
    assert_eq!(laptop.page_error(), None);
}

/// A version before window sessions were synced publishes none.
#[test]
fn a_snapshot_of_an_older_version_removes_no_session() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    laptop.write("sessions/work.json", &session("work", 1));
    laptop.tick();
    let mut desk = Machine::new(folder.path(), "desk", "");
    desk.tick();
    std::fs::remove_file(desk.file("sessions/work.json")).unwrap();
    desk.edit("hud-duration-ms: 2500\n");
    let id = desk.app.sync_report()["machine"]
        .as_str()
        .unwrap()
        .to_owned();
    let file = folder
        .path()
        .join("Tessera/machines")
        .join(id)
        .join("manifest.json");
    let mut manifest: Manifest = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    manifest.format = 1;
    assert!(manifest.edits.take().is_some());
    std::fs::write(&file, serde_json::to_vec(&manifest).unwrap()).unwrap();

    laptop.after(60);

    assert!(!laptop.config_text().contains("hud-duration-ms: 2500"));
    assert_eq!(laptop.text("sessions/work.json"), Some(session("work", 1)));
}

/// The machine id, as in the folder.
fn id(machine: &Machine) -> String {
    machine.app.sync_report()["machine"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Moves the snapshot of `machine` out of the folder: no other machine sees it.
fn hide(folder: &Path, machine: &Machine) {
    let from = folder.join("Tessera/machines").join(id(machine));
    let to = folder.join("away").join(id(machine));
    std::fs::create_dir_all(folder.join("away")).unwrap();
    std::fs::rename(from, to).unwrap();
}

/// Puts back the snapshot that `hide` moved.
fn show(folder: &Path, machine: &Machine) {
    let to = folder.join("Tessera/machines").join(id(machine));
    let from = folder.join("away").join(id(machine));
    std::fs::rename(from, to).unwrap();
}

#[test]
fn an_answer_never_drops_a_value_the_user_was_not_shown() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let mut laptop = Machine::new(f, "laptop", "");
    let mut desk = Machine::new(f, "desk", "");
    let mut tower = Machine::new(f, "tower", "");
    laptop.tick();
    desk.tick();
    tower.tick();
    laptop.edit("hud-duration-ms: 1100\n");
    hide(f, &laptop);
    desk.edit("hud-duration-ms: 1200\n");
    hide(f, &desk);
    tower.edit("hud-duration-ms: 1300\n");
    show(f, &desk);
    desk.after(60);
    desk.edit("hud-duration-ms: 1200\nwindow-margin-size: 9\n");
    show(f, &laptop);
    laptop.after(60);
    laptop.after(60);
    let shown = laptop.app.sync_report()["conflicts"].to_string();
    laptop
        .app
        .handle(Input::Preferences(contributed_change(
            SECTION,
            &SyncChange::Resolve {
                key: laptop.answer_key("hud-duration-ms"),
                take_remote: false,
            },
            false,
        )))
        .result
        .unwrap();
    tower.after(60);
    tower.after(60);
    assert!(shown.contains("1300") || tower.config_text().contains("hud-duration-ms: 1300"));
}

/// Every machine edits every key with a value never used before, and removes keys too when
/// `removals`. A value stays until a machine that holds it replaces or removes it, and then
/// it never returns. The 25 seeds run in parts, side by side.
#[rstest::rstest]
#[case::edits(false)]
#[case::edits_and_removals(true)]
fn concurrent_edits_of_the_same_keys_stay_or_are_listed(
    #[case] removals: bool,
    #[values(2, 3)] count: usize,
    #[values(0, 1, 2, 3, 4)] part: u64,
) {
    const KEYS: [&str; 2] = ["hud-duration-ms", "window-margin-size"];
    fn value(text: &str, key: &str) -> Option<u64> {
        text.lines()
            .find_map(|line| line.strip_prefix(&format!("{key}: ")))
            .map(|held| held.parse().unwrap())
    }
    let mut bad = Vec::new();
    for seed in part * 5 + 1..=part * 5 + 5 {
        let folders: Vec<_> = (0..count).map(|_| tempfile::tempdir().unwrap()).collect();
        let mut machines: Vec<Machine> = folders
            .iter()
            .map(|folder| Machine::new(folder.path(), "m", ""))
            .collect();
        machines[0].tick();
        for to in 1..count {
            deliver(&machines[0], folders[0].path(), folders[to].path());
            machines[to].tick();
        }
        let mut state = seed;
        let mut roll = |sides: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(state >> 33).unwrap() % sides
        };
        let mut live = [
            std::collections::BTreeSet::new(),
            std::collections::BTreeSet::new(),
        ];
        let mut next = 10_u64;
        for _ in 0..30 {
            let index = roll(count);
            match roll(4) {
                0 => machines[index].after(60),
                1 | 2 => {
                    let to = (index + 1 + roll(count - 1)) % count;
                    deliver(&machines[index], folders[index].path(), folders[to].path());
                }
                _ => {
                    let at = roll(2);
                    next += 1;
                    let text = machines[index].config_text();
                    if let Some(old) = value(&text, KEYS[at]) {
                        live[at].remove(&old);
                    }
                    let mut out = String::new();
                    if !(removals && roll(3) == 0) {
                        live[at].insert(next);
                        out = format!("{}: {next}\n", KEYS[at]);
                    }
                    if let Some(other) = value(&text, KEYS[1 - at]) {
                        out += &format!("{}: {other}\n", KEYS[1 - at]);
                    }
                    machines[index].edit(&out);
                }
            }
        }
        for _ in 0..8 {
            for index in 0..count {
                machines[index].after(60);
                for to in (0..count).filter(|to| *to != index) {
                    deliver(&machines[index], folders[index].path(), folders[to].path());
                }
            }
        }
        for (at, key) in KEYS.iter().enumerate() {
            // A machine may write a removed margin as its built-in value, 0.
            let states: std::collections::BTreeSet<Option<u64>> = machines
                .iter()
                .map(|machine| value(&machine.config_text(), key).filter(|held| *held != 0))
                .collect();
            let held: std::collections::BTreeSet<u64> = states.iter().flatten().copied().collect();
            let listed: Vec<bool> = machines
                .iter()
                .map(|m| m.app.sync_report()["conflicts"].to_string().contains(key))
                .collect();
            let any = listed.iter().any(|listed| *listed);
            if held != live[at] || (states.len() > 1) != any {
                bad.push(format!("{count} machines seed {seed} {key}: live {:?} held {states:?} listed {listed:?}", live[at]));
            }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The list holds one value of each key, so a second conflict replaces the first.
#[test]
fn an_answer_leaves_the_value_of_a_conflict_that_another_one_replaced() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let mut laptop = Machine::new(f, "laptop", "");
    let mut desk = Machine::new(f, "desk", "");
    let mut tower = Machine::new(f, "tower", "");
    laptop.tick();
    desk.tick();
    tower.tick();
    laptop.edit("hud-duration-ms: 1100\n");
    hide(f, &laptop);
    desk.edit("hud-duration-ms: 1200\n");
    hide(f, &desk);
    tower.edit("hud-duration-ms: 1300\n");
    show(f, &desk);
    show(f, &laptop);
    laptop.after(60);
    laptop.after(60);
    let shown = laptop.app.sync_report()["conflicts"].to_string();
    laptop
        .app
        .handle(Input::Preferences(contributed_change(
            SECTION,
            &SyncChange::Resolve {
                key: laptop.answer_key("hud-duration-ms"),
                take_remote: false,
            },
            false,
        )))
        .result
        .unwrap();
    for (machine, own) in [(&mut desk, "1200"), (&mut tower, "1300")] {
        machine.after(60);
        machine.after(60);
        assert!(
            shown.contains(own) || machine.config_text().contains(own),
            "{own} was replaced and never listed: {shown}"
        );
    }
}

/// Four polls of each machine.
fn rounds(machines: &mut [&mut Machine]) {
    for _ in 0..4 {
        for machine in machines.iter_mut() {
            machine.after(60);
        }
    }
}

#[test]
fn pinning_a_synced_key_keeps_it_on_the_other_machine() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();
    laptop.edit("hud-duration-ms: 1500\n");
    desk.after(60);
    assert!(desk.config_text().contains("hud-duration-ms: 1500"));
    desk.edit("hud-duration-ms: 1500\nsync-local-keys:\n  - hud-duration-ms\n");
    laptop.after(60);
    assert!(laptop.config_text().contains("hud-duration-ms: 1500"));
}

#[test]
fn third_machine_gets_an_edit_of_a_key_the_middle_one_pins() {
    let folder = tempfile::tempdir().unwrap();
    let pin = "sync-local-keys:\n  - hud-duration-ms\n";
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", pin);
    let mut tower = Machine::new(folder.path(), "tower", "");
    laptop.tick();
    desk.tick();
    tower.tick();
    laptop.edit("hud-duration-ms: 1500\n");
    desk.after(60);
    desk.edit(&format!("window-margin-size: 9\n{pin}"));
    rounds(&mut [&mut tower, &mut laptop, &mut desk]);
    laptop.edit("hud-duration-ms: 1500\nwindow-margin-size: 9\nfocus-follows-mouse: true\n");
    rounds(&mut [&mut tower, &mut laptop, &mut desk]);
    assert!(tower.config_text().contains("focus-follows-mouse: true"));
    assert!(tower.config_text().contains("hud-duration-ms: 1500"));
}

/// What `machine` recorded at its last export or import.
fn base_file(machine: &Machine) -> PathBuf {
    sync_dir(machine.state.path()).join("base/snapshot.json")
}

#[test]
fn a_lost_base_write_after_a_publish_does_not_hide_the_next_edit() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();
    let record = |machine: &Machine| -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(base_file(machine)).unwrap()).unwrap()
    };
    let before = record(&laptop);
    laptop.edit("hud-duration-ms: 1500\n");
    // The record names the snapshot before the publish; what was published is written after it.
    let mut crashed = record(&laptop);
    for field in ["seen", "exported"] {
        crashed[field] = before[field].clone();
    }
    std::fs::write(base_file(&laptop), crashed.to_string()).unwrap();
    desk.after(60);
    assert!(desk.config_text().contains("hud-duration-ms: 1500"));
    laptop.edit("hud-duration-ms: 2500\n");
    rounds(&mut [&mut desk, &mut laptop]);
    laptop.edit("hud-duration-ms: 2500\nwindow-margin-size: 9\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert!(desk.config_text().contains("window-margin-size: 9"));
    assert!(desk.config_text().contains("hud-duration-ms: 2500"));
}

/// The record and the snapshot of `machine` as its version before the edits wrote them.
fn just_updated(folder: &Path, machine: &Machine) {
    let base: serde_json::Value =
        serde_json::from_slice(&std::fs::read(base_file(machine)).unwrap()).unwrap();
    let old = serde_json::json!({ "seen": base["seen"], "files": base["files"] });
    std::fs::write(base_file(machine), old.to_string()).unwrap();
    let file = folder
        .join("Tessera/machines")
        .join(id(machine))
        .join("manifest.json");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    manifest["format"] = 1.into();
    manifest.as_object_mut().unwrap().remove("edits");
    std::fs::write(&file, manifest.to_string()).unwrap();
}

#[test]
fn an_edit_published_by_the_older_version_survives_its_own_update() {
    let folder = tempfile::tempdir().unwrap();
    let f = folder.path();
    let mut laptop = Machine::new(f, "laptop", "");
    let mut desk = Machine::new(f, "desk", "");
    laptop.tick();
    desk.tick();
    desk.edit("hud-duration-ms: 2500\n");
    laptop.after(60);
    laptop.edit("hud-duration-ms: 1500\n");
    just_updated(f, &laptop);
    hide(f, &laptop);
    desk.edit("hud-duration-ms: 2500\nwindow-margin-size: 9\n");
    show(f, &laptop);
    laptop.after(60);
    desk.after(60);
    assert!(laptop.config_text().contains("hud-duration-ms: 1500"));
    assert_eq!(laptop.conflicts()[0]["key"], "hud-duration-ms");
}

#[test]
fn an_updated_machine_takes_the_edit_of_one_that_read_its_last_snapshot() {
    let folder = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(folder.path(), "laptop", "");
    let mut desk = Machine::new(folder.path(), "desk", "");
    laptop.tick();
    desk.tick();
    laptop.edit("hud-duration-ms: 1500\n");
    desk.after(60);
    just_updated(folder.path(), &laptop);
    desk.edit("hud-duration-ms: 2500\n");
    laptop.after(60);
    assert!(laptop.config_text().contains("hud-duration-ms: 2500"));
    assert_eq!(laptop.conflicts(), serde_json::json!([]));
}

fn snapshot(folder: &Path, m: &Machine) -> PathBuf {
    folder
        .join("Tessera/machines")
        .join(id(m))
        .join("manifest.json")
}

fn set_format(file: &Path, format: u32) {
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    value["format"] = format.into();
    std::fs::write(file, value.to_string()).unwrap();
}

#[test]
fn first_sync_takes_only_the_other_computers_changes() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "window-margin-size: 13\ntheme: dark\n");
    let mut laptop = Machine::new(f, "", "hud-duration-ms: 2500\ntheme: light\n");
    desk.tick();
    laptop.tick();
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    assert!(laptop.config_text().contains("hud-duration-ms: 2500"));
    assert_eq!(laptop.conflicts().as_array().unwrap().len(), 1);
    assert_eq!(laptop.conflicts()[0]["key"], "theme");
    desk.after(60);
    assert!(desk.config_text().contains("hud-duration-ms: 2500"));
}

/// The key inside a copied conflict file is still the one of the original, and one key is one row.
#[test]
fn a_copied_conflict_file_adds_no_second_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(f, "desk", "theme: dark\n");
    let mut laptop = Machine::new(f, "", "theme: light\n");
    desk.tick();
    laptop.tick();
    let conflicts = sync_dir(laptop.state.path()).join("conflicts");
    std::fs::copy(conflicts.join("theme.json"), conflicts.join("copy.json")).unwrap();

    assert_eq!(laptop.conflicts().as_array().unwrap().len(), 1);
    assert!(conflicts.join("copy.json").exists());
}

#[test]
fn first_sync_lists_names_and_versions_even_when_the_generation_was_read() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut laptop = Machine::new(f, "", "");
    let mut desk = Machine::new(f, "desk", "");
    laptop.tick();
    desk.tick();
    let file = snapshot(f, &laptop);
    let mut value: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert!(!value["label"].as_str().unwrap().is_empty());
    assert!(matches!(
        value["system"].as_str(),
        Some("Linux" | "macOS" | "Windows")
    ));
    assert_eq!(
        desk.app.sync_report()["machines"][0]["label"],
        value["label"]
    );
    value["system"] = "other".into();
    std::fs::write(&file, value.to_string()).unwrap();
    for format in [3, 1] {
        set_format(&file, format);
        desk.after(60);
        let report = desk.app.sync_report();
        assert_eq!(report["machines"][0]["format"], format);
        assert!(report["machines"][0]["system"].is_null());
        assert_eq!(report["incomplete"], serde_json::json!({}));
    }
    laptop.after(60);
    desk.after(60);
    assert_eq!(desk.app.sync_report()["machines"][0]["format"], 2);
    set_format(&file, 1);
    desk.after(60);
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    desk.after(60);
    assert_eq!(desk.app.sync_report()["machines"], serde_json::json!([]));
}

#[rstest::rstest]
#[case(false)]
#[case(true)]
fn first_sync_late_delivery_preserves_every_entry(#[case] legacy: bool) {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path();
    let mut desk = Machine::new(
        f,
        "desk",
        "window-margin-size: 13\nprofiles:\n  - name: docked\n    set:\n      window-margin-size: 17\n",
    );
    let mut tower = Machine::new(f, "tower", "");
    let mut laptop = Machine::new(f, "laptop", "");
    desk.write("sessions/work.json", &session("work", 1));
    desk.write("layouts/grid.js", "export default 'grid';");
    desk.tick();
    tower.tick();
    rounds(&mut [&mut desk, &mut tower]);
    for machine in [&desk, &tower] {
        if legacy {
            just_updated(f, machine);
            set_format(&snapshot(f, machine), 1);
        }
        hide(f, machine);
    }
    laptop.tick();
    std::fs::remove_dir_all(snapshot(f, &laptop).parent().unwrap()).unwrap();
    laptop.after(60);
    assert!(snapshot(f, &laptop).is_file());
    for machine in [&desk, &tower] {
        show(f, machine);
    }
    rounds(&mut [&mut desk, &mut tower, &mut laptop]);
    let before = published(f);
    rounds(&mut [&mut desk, &mut tower, &mut laptop]);
    assert_eq!(before, published(f));
    for machine in [&desk, &tower, &laptop] {
        assert_eq!(machine.conflicts(), serde_json::json!([]));
        assert!(machine.config_text().contains("window-margin-size: 13"));
        assert!(machine.config_text().contains("docked"));
        assert_eq!(machine.text("sessions/work.json"), Some(session("work", 1)));
        assert_eq!(
            machine.text("layouts/grid.js").as_deref(),
            Some("export default 'grid';")
        );
    }
}

#[test]
fn shared_shortcut_resolves_the_same_modifiers_on_every_system() {
    use tessera_ui::preferences::{ModifierNames, modifier_label};
    let dir = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(dir.path(), "desk", "mod1: [option, command, shift]\n");
    let mut laptop = Machine::new(dir.path(), "laptop", "");
    desk.tick();
    laptop.tick();
    let model = preferences_model(&laptop.app);
    let group = model.shortcuts.modifier_groups[0].as_ref().unwrap();
    let l = model.localizer();
    for (names, expected) in [
        (ModifierNames::Glyphs, ["⌥", "⌘", "⇧"]),
        (ModifierNames::Super, ["Alt", "Super", "Shift"]),
        (ModifierNames::Win, ["Alt", "Win", "Shift"]),
    ] {
        assert_eq!(
            group
                .iter()
                .map(|k| modifier_label(k, names, &l))
                .collect::<Vec<_>>(),
            expected
        );
    }
}

#[test]
fn first_sync_starts_a_matching_profile_and_leaves_two_lists_in_conflict() {
    use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
    use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
    let dir = tempfile::tempdir().unwrap();
    let profile = "profiles:\n  - name: evening\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      window-margin-size: 15\n";
    let mut desk = Machine::new(dir.path(), "desk", profile);
    let mut laptop = Machine::new(dir.path(), "laptop", "");
    let clock = std::sync::Arc::new(FakeWallClock::default());
    clock.set(Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(19, 0).unwrap(),
    }));
    laptop
        .app
        .install_context_profiles(Box::new(FakeContextProfiles::new(clock)));
    desk.tick();
    laptop.tick();
    laptop.tick();
    assert_eq!(
        laptop.app.active_profile().map(|p| p.as_str().to_owned()),
        Some("evening".to_owned())
    );
    assert!(laptop.conflicts().as_array().unwrap().is_empty());
    let mut third = Machine::new(dir.path(), "third", &profile.replace("evening", "night"));
    third.tick();
    rounds(&mut [&mut third, &mut desk, &mut laptop]);
    for (m, name) in [(&desk, "evening"), (&laptop, "evening"), (&third, "night")] {
        assert_eq!(m.conflicts().as_array().unwrap().len(), 1);
        assert_eq!(m.conflicts()[0]["key"], "profiles");
        assert!(m.config_text().contains(name));
    }
}

#[test]
fn changing_folders_publishes_without_a_new_edit() {
    let old = tempfile::tempdir().unwrap();
    let new = tempfile::tempdir().unwrap();
    let mut laptop = Machine::new(old.path(), "laptop", "hud-duration-ms: 2200\n");
    let mut desk = Machine::new(new.path(), "desk", "window-margin-size: 13\n");
    let mut tower = Machine::new(new.path(), "tower", "");
    laptop.tick();
    desk.tick();
    tower.tick();
    laptop
        .app
        .handle(Input::Preferences(contributed_change(
            SECTION,
            &SyncChange::SetFolder(new.path().display().to_string()),
            false,
        )))
        .result
        .unwrap();
    assert!(snapshot(new.path(), &laptop).is_file());
    rounds(&mut [&mut desk, &mut laptop, &mut tower]);
    for m in [&desk, &tower, &laptop] {
        assert!(m.config_text().contains("hud-duration-ms: 2200"));
        assert!(m.config_text().contains("window-margin-size: 13"));
        assert_eq!(m.conflicts(), serde_json::json!([]));
    }
}

#[rstest::rstest]
#[case::absent(false)]
#[case::saved(true)]
fn first_sync_takes_the_folder_on_a_fresh_start(#[case] saved: bool) {
    let dir = tempfile::tempdir().unwrap();
    let mut desk = Machine::new(dir.path(), "desk", "window-margin-size: 13\ntheme: dark\n");
    let mut laptop = Machine::new(dir.path(), "laptop", "");
    desk.tick();
    std::fs::remove_file(&laptop.config_file).unwrap();
    if saved {
        tessera_config::persistence::save_config(
            &laptop.config_file,
            &tessera_config::AppConfig::default(),
        )
        .unwrap();
    }
    laptop.app.handle(Input::Reload).result.unwrap();
    laptop.tick();
    assert_eq!(laptop.conflicts(), serde_json::json!([]));
    assert!(laptop.config_text().contains("window-margin-size: 13"));
    assert!(laptop.config_text().contains("theme: dark"));
    let manifest: Manifest =
        serde_json::from_slice(&std::fs::read(snapshot(dir.path(), &laptop)).unwrap()).unwrap();
    assert!(
        !manifest
            .edits
            .unwrap()
            .values()
            .any(|c| c.contains_key(&id(&laptop)))
    );
}

#[rstest::rstest]
#[case::on(true, true)]
#[case::off(false, true)]
#[case::never(false, false)]
fn upgrading_keeps_the_folder_switch_and_only_shared_conflicts(
    #[case] enabled: bool,
    #[case] chosen: bool,
) {
    let dir = tempfile::tempdir().unwrap();
    let mut machine = Machine::new(dir.path(), "desk", "screen-padding-top: 42\n");
    let path = sync_dir(machine.state.path());
    let state = SyncState::open(&path).unwrap();
    let folder = chosen.then(|| dir.path().to_path_buf());
    state
        .save_settings(&SyncSettings {
            folder: folder.clone(),
            machine_label: "desk".into(),
            enabled,
        })
        .unwrap();
    let conflicts = state.conflicts_dir();
    std::fs::create_dir_all(&conflicts).unwrap();
    for key in ["theme", "screen-padding-top"] {
        let record = serde_json::json!({"key":key,"local":42,"remote":12,"machine":"12345678","label":"other","generation":1});
        std::fs::write(conflicts.join(format!("{key}.json")), record.to_string()).unwrap();
    }
    machine.app.open_sync(Some(path));
    machine.tick();
    assert_eq!(machine.app.sync_report()["enabled"], enabled);
    assert_eq!(state.settings().unwrap().folder, folder);
    assert_eq!(machine.conflicts().as_array().unwrap().len(), 1);
    assert_eq!(machine.conflicts()[0]["key"], "theme");
    assert!(machine.config_text().contains("screen-padding-top: 42"));
    assert!(!conflicts.join("screen-padding-top.json").exists());
}

#[test]
fn an_unreachable_folder_is_reported_and_recovers() {
    let parent = tempfile::tempdir().unwrap();
    let folder = parent.path().join("cloud");
    std::fs::create_dir(&folder).unwrap();
    let mut desk = Machine::new(&folder, "desk", "");
    desk.tick();
    let away = parent.path().join("away");
    std::fs::rename(&folder, &away).unwrap();
    desk.after(60);
    assert!(state(&preferences_model(&desk.app)).unreachable);
    std::fs::rename(&away, &folder).unwrap();
    desk.after(60);
    assert!(!state(&preferences_model(&desk.app)).unreachable);
}

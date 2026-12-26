// SPDX-License-Identifier: Elastic-2.0
//! The snapshot under the id of a computer is not the one it wrote last: a cloud program put an
//! older one back, or a copy of the computer writes there too.
use super::*;
use tessera_app_test_support::assert_eq;

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().map(Result::unwrap) {
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A new computer that starts as a copy of `machine`, state folder included.
fn copy_of(machine: &Machine, folder: &Path) -> Machine {
    let mut copy = Machine::new(folder, "copy", "");
    copy_dir(machine.state.path(), copy.state.path());
    std::fs::write(&copy.config_file, machine.config_text()).unwrap();
    restart(&mut copy);
    copy
}

fn gap(machine: &Machine) -> Option<String> {
    let text = machine.config_text();
    let line = text
        .lines()
        .find(|line| line.starts_with("window-margin-size:"));
    line.map(str::to_owned)
}

/// The cloud program keeps an older file under the name and renames the new one.
#[rstest::rstest]
#[case::the_manifest(&["manifest.json"])]
#[case::the_settings(&["shared.yml"])]
#[case::both(&["manifest.json", "shared.yml"])]
fn a_conflicted_copy_of_an_own_file_does_not_hide_an_edit(#[case] names: &[&str]) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    rounds(&mut [&mut desk, &mut laptop]);
    let machine = id(&laptop);
    let own = snapshot(dir.path(), &laptop).parent().unwrap().to_owned();
    let before: Vec<_> = names
        .iter()
        .map(|name| std::fs::read(own.join(name)).unwrap())
        .collect();
    laptop.edit("window-margin-size: 13\n");
    for (name, old) in names.iter().zip(before) {
        std::fs::rename(
            own.join(name),
            own.join(format!("{name} (conflicted copy)")),
        )
        .unwrap();
        std::fs::write(own.join(name), old).unwrap();
    }
    rounds(&mut [&mut desk, &mut laptop]);
    for held in [&desk, &laptop] {
        assert_eq!(gap(held).as_deref(), Some("window-margin-size: 13"));
        assert_eq!(held.conflicts(), serde_json::json!([]));
    }
    assert_eq!(id(&laptop), machine, "it is the same computer");
    let settled = published(dir.path());
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(published(dir.path()), settled, "nothing is left to publish");
}

/// Both change one setting: each keeps its value and says so, and an answer ends it everywhere.
#[rstest::rstest]
fn a_computer_and_its_copy_lose_no_edit(#[values(false, true)] copy_first: bool) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    laptop.edit("window-margin-size: 5\n");
    rounds(&mut [&mut desk, &mut laptop]);
    let mut copy = copy_of(&laptop, dir.path());
    if copy_first {
        copy.edit("window-margin-size: 34\n");
        desk.after(60);
        laptop.edit("window-margin-size: 21\n");
    } else {
        laptop.edit("window-margin-size: 21\n");
        desk.after(60);
        copy.edit("window-margin-size: 34\n");
    }
    rounds(&mut [&mut desk, &mut laptop, &mut copy]);
    let ids = std::collections::BTreeSet::from([id(&desk), id(&laptop), id(&copy)]);
    assert_eq!(ids.len(), 3, "each computer has its own id");
    assert_eq!(gap(&laptop).as_deref(), Some("window-margin-size: 21"));
    assert_eq!(gap(&copy).as_deref(), Some("window-margin-size: 34"));
    for machine in [&laptop, &copy] {
        assert_eq!(machine.conflicts()[0]["key"], "window-margin-size");
    }
}

/// Each changes another setting: all three computers get both.
#[rstest::rstest]
fn a_computer_and_its_copy_exchange_their_settings(#[values(false, true)] copy_first: bool) {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    laptop.edit("window-margin-size: 5\n");
    rounds(&mut [&mut desk, &mut laptop]);
    let mut copy = copy_of(&laptop, dir.path());
    let gap = "window-margin-size: 21\n";
    let hud = "window-margin-size: 5\nhud-duration-ms: 2500\n";
    if copy_first {
        copy.edit(hud);
        laptop.edit(gap);
    } else {
        laptop.edit(gap);
        copy.edit(hud);
    }
    rounds(&mut [&mut desk, &mut laptop, &mut copy]);
    for machine in [&desk, &laptop, &copy] {
        let text = machine.config_text();
        assert!(text.contains("window-margin-size: 21"), "{text}");
        assert!(text.contains("hud-duration-ms: 2500"), "{text}");
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// A backup put the state folder back. The computer cannot tell this from a copy, so it goes on
/// under a new id; the value it published and forgot stays, or the user is asked.
#[test]
fn a_state_folder_from_a_backup_loses_no_edit() {
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    let backup = tempfile::tempdir().unwrap();
    copy_dir(laptop.state.path(), backup.path());
    laptop.edit("window-margin-size: 13\n");
    desk.after(60);
    copy_dir(backup.path(), laptop.state.path());
    restart(&mut laptop);
    laptop.edit("window-margin-size: 21\n");
    rounds(&mut [&mut desk, &mut laptop]);
    assert_eq!(gap(&laptop).as_deref(), Some("window-margin-size: 21"));
    let asked = [&desk, &laptop].map(|m| m.conflicts() != serde_json::json!([]));
    assert!(
        gap(&desk) == gap(&laptop) || asked == [true, true],
        "{:?} {asked:?}",
        gap(&desk)
    );
}

/// Both published under the old id, each into its own copy of the folder, before the cloud program
/// put the snapshot of one over the other one.
#[rstest::rstest]
fn an_edit_published_under_a_shared_id_is_not_lost(#[values(false, true)] copy_wins: bool) {
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (one, two) = (one.path(), two.path());
    let mut laptop = Machine::new(one, "laptop", "");
    laptop.edit(
        "window-margin-size: 5
",
    );
    let mut copy = Machine::new(two, "copy", "");
    let settings = std::fs::read(sync_dir(copy.state.path()).join("settings.json")).unwrap();
    copy_dir(laptop.state.path(), copy.state.path());
    std::fs::write(sync_dir(copy.state.path()).join("settings.json"), settings).unwrap();
    std::fs::write(&copy.config_file, laptop.config_text()).unwrap();
    deliver(&laptop, one, two);
    restart(&mut copy);
    laptop.edit(
        "window-margin-size: 21
",
    );
    copy.edit(
        "window-margin-size: 34
",
    );
    assert_eq!(id(&laptop), id(&copy), "neither saw the other one yet");
    if copy_wins {
        deliver(&copy, two, one);
    } else {
        deliver(&laptop, one, two);
    }
    for _ in 0..3 {
        laptop.after(60);
        copy.after(60);
        // The two have different ids from here on.
        assert_ne!(id(&laptop), id(&copy));
        deliver(&laptop, one, two);
        deliver(&copy, two, one);
    }
    assert_eq!(gap(&laptop).as_deref(), Some("window-margin-size: 21"));
    assert_eq!(gap(&copy).as_deref(), Some("window-margin-size: 34"));
    for machine in [&laptop, &copy] {
        assert_eq!(machine.conflicts()[0]["key"], "window-margin-size");
    }
}

/// The folder takes no snapshot for longer than the computer remembers its own ones, and then its
/// copy publishes. The computer still tells that snapshot from its own.
#[cfg(unix)]
#[test]
fn a_folder_that_refuses_many_snapshots_does_not_hide_a_copy() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let (mut desk, mut laptop) = pair(dir.path());
    rounds(&mut [&mut desk, &mut laptop]);
    let mut copy = copy_of(&laptop, dir.path());
    let own = snapshot(dir.path(), &laptop).parent().unwrap().to_owned();
    let set = |mode| {
        std::fs::set_permissions(&own, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let before = published(dir.path());
    set(0o555);
    laptop.edit("window-margin-size: 13\n");
    for _ in 0..70 {
        laptop.after(60);
    }
    set(0o755);
    assert_eq!(published(dir.path()), before);
    laptop.after(60);
    let next = |(label, generation): &(String, u64)| (label.clone(), generation + 1);
    assert_eq!(
        published(dir.path())[1],
        next(&before[1]),
        "one edit is one snapshot, however often the folder refused it"
    );
    copy.edit("window-margin-size: 34\n");
    rounds(&mut [&mut laptop, &mut copy, &mut desk]);
    assert_ne!(id(&laptop), id(&copy));
    assert_eq!(gap(&laptop).as_deref(), Some("window-margin-size: 13"));
    assert_eq!(gap(&copy).as_deref(), Some("window-margin-size: 34"));
}

/// How the desk comes to know the edits that a computer and its copy made under one id.
#[derive(Clone, Copy, Debug, PartialEq)]
enum DeskReads {
    Computer,
    /// First the computer, then a later snapshot of the copy.
    Both,
    /// Nothing itself: another computer read the computer and the desk read that one.
    ThroughAnother,
}

/// The desk carries the edit of one of the two: it does not replace the edit of the other one.
#[rstest::rstest]
fn a_third_computer_does_not_carry_one_copy_over_the_other(
    #[values(false, true)] setting: bool,
    #[values(false, true)] desk_first: bool,
    #[values(DeskReads::Computer, DeskReads::Both, DeskReads::ThroughAnother)] reads: DeskReads,
) {
    let name = "layouts/a.js";
    let key = if setting { "window-margin-size" } else { name };
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (one, two) = (one.path(), two.path());
    let (mut desk, mut laptop) = pair(one);
    laptop.write(name, "v1");
    laptop.edit("window-margin-size: 5\n");
    rounds(&mut [&mut desk, &mut laptop]);
    let mut copy = Machine::new(two, "copy", "");
    let settings = std::fs::read(sync_dir(copy.state.path()).join("settings.json")).unwrap();
    copy_dir(laptop.state.path(), copy.state.path());
    std::fs::write(sync_dir(copy.state.path()).join("settings.json"), settings).unwrap();
    std::fs::write(&copy.config_file, laptop.config_text()).unwrap();
    copy.write(name, "v1");
    deliver(&laptop, one, two);
    deliver(&desk, one, two);
    restart(&mut copy);
    copy.after(60);
    assert_eq!(id(&laptop), id(&copy));

    let change = |machine: &mut Machine, gap: u32, text: &str| {
        if setting {
            machine.edit(&format!("window-margin-size: {gap}\n"));
        } else {
            machine.write(name, text);
            machine.after(60);
        }
    };
    change(&mut laptop, 21, "of the laptop");
    change(&mut copy, 34, "of the copy");
    let mut other = None;
    if reads == DeskReads::ThroughAnother {
        let mut tower = Machine::new(one, "tower", "");
        tower.after(60);
        // Only the tower read the laptop: its snapshot is gone when the desk looks.
        deliver(&copy, two, one);
        other = Some(tower);
    }
    desk.after(60);
    if reads == DeskReads::Both {
        copy.edit("window-margin-size: 34\nhud-duration-ms: 2500\n");
        deliver(&copy, two, one);
        desk.after(60);
    }
    deliver(&copy, two, one);
    for _ in 0..6 {
        laptop.after(60);
        desk.after(60);
        if let Some(tower) = &mut other {
            tower.after(60);
            deliver(tower, one, two);
        }
        if desk_first {
            deliver(&desk, one, two);
            copy.after(60);
            deliver(&laptop, one, two);
        } else {
            deliver(&laptop, one, two);
            copy.after(60);
            deliver(&desk, one, two);
        }
        copy.after(60);
        deliver(&copy, two, one);
    }

    assert_ne!(id(&laptop), id(&copy));
    let held = |machine: &Machine| {
        if setting {
            gap(machine)
        } else {
            machine.text(name)
        }
    };
    let (of_laptop, of_copy) = if setting {
        ("window-margin-size: 21", "window-margin-size: 34")
    } else {
        ("of the laptop", "of the copy")
    };
    assert_eq!(held(&laptop).as_deref(), Some(of_laptop));
    assert_eq!(held(&copy).as_deref(), Some(of_copy));
    assert_eq!(copy.conflicts()[0]["key"], key);

    // The answer ends it on all of them.
    super::losses::resolve(&mut copy, key, false);
    for _ in 0..4 {
        copy.after(60);
        deliver(&copy, two, one);
        for machine in [&mut desk, &mut laptop].into_iter().chain(&mut other) {
            machine.after(60);
            deliver(machine, one, two);
        }
    }
    for machine in [&desk, &laptop, &copy].into_iter().chain(&other) {
        assert_eq!(held(machine).as_deref(), Some(of_copy));
        assert_eq!(machine.conflicts(), serde_json::json!([]));
    }
}

/// The computer was copied before its first sync, so neither has a snapshot of its own. The desk
/// changed the script after it read the computer, and the copy reads only the desk.
#[test]
fn a_third_computer_does_not_replace_the_script_of_a_copy_that_never_synced() {
    let name = "layouts/a.js";
    let (one, two) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (one, two) = (one.path(), two.path());
    let mut laptop = Machine::new(one, "laptop", "");
    let mut copy = Machine::new(two, "copy", "");
    let settings = std::fs::read(sync_dir(copy.state.path()).join("settings.json")).unwrap();
    copy_dir(laptop.state.path(), copy.state.path());
    std::fs::write(sync_dir(copy.state.path()).join("settings.json"), settings).unwrap();
    restart(&mut copy);
    assert_eq!(id(&laptop), id(&copy));
    laptop.write(name, "of the laptop");
    copy.write(name, "of the copy");
    laptop.after(60);
    let mut desk = Machine::new(one, "desk", "");
    desk.after(60);
    desk.write(name, "of the desk");
    desk.after(60);

    deliver(&desk, one, two);
    copy.after(60);
    assert_ne!(id(&laptop), id(&copy));
    assert_eq!(copy.text(name).as_deref(), Some("of the copy"));
    assert_eq!(copy.conflicts()[0]["remote"], "of the desk");
}

/// Two computers and one that is copied at some point, each with its own copy of the folder that a
/// cloud program delivers in any order. All of them edit one script. A text is gone only when a
/// computer that held it replaced it by hand.
#[test]
fn copies_in_any_order_lose_no_text() {
    // Each of the first five lost a text before a repair.
    let seeds = [221, 906, 1565, 1736, 1757].into_iter().chain(0..20);
    let bad: Vec<_> = seeds.filter_map(lost_with_a_copy).collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The steps of `seed` when a text is lost.
fn lost_with_a_copy(seed: u64) -> Option<String> {
    let name = "layouts/a.js";
    let folders: Vec<_> = (0..4).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut machines: Vec<Machine> = folders
        .iter()
        .map(|folder| Machine::new(folder.path(), "m", ""))
        .collect();
    for (at, machine) in machines.iter_mut().enumerate() {
        let dir = sync_dir(machine.state.path());
        std::fs::write(dir.join("machine-id"), format!("{:032x}", at + 1)).unwrap();
        machine.app.open_sync(Some(dir));
    }
    let mut state = seed;
    let mut roll = |sides: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(state >> 33).unwrap() % sides
    };
    let (mut texts, mut log) = (std::collections::BTreeSet::new(), vec![seed.to_string()]);
    // The fourth computer starts as a copy of the first one at this step.
    let copied = 5 + roll(20);
    for step in 0..60 {
        if step == copied {
            let settings = sync_dir(machines[3].state.path()).join("settings.json");
            let own = std::fs::read(&settings).unwrap();
            copy_dir(machines[0].state.path(), machines[3].state.path());
            std::fs::write(settings, own).unwrap();
            std::fs::write(&machines[3].config_file, machines[0].config_text()).unwrap();
            if let Some(text) = machines[0].text(name) {
                machines[3].write(name, &text);
            }
            copy_dir(folders[0].path(), folders[3].path());
            restart(&mut machines[3]);
            log.push("copy".into());
        }
        let count = if step < copied { 3 } else { 4 };
        let at = roll(count);
        match roll(5) {
            0 => {
                let text = format!("text {step}");
                if let Some(before) = machines[at].text(name) {
                    texts.remove(&before);
                }
                machines[at].write(name, &text);
                log.push(format!("{at} writes {text}"));
                texts.insert(text);
            }
            1 | 2 => {
                machines[at].after(60);
                log.push(format!("{at} polls"));
            }
            _ => {
                let to = (at + 1 + roll(count - 1)) % count;
                deliver(&machines[at], folders[at].path(), folders[to].path());
                log.push(format!("{at} reaches {to}"));
            }
        }
    }
    for _ in 0..6 {
        for at in 0..4 {
            machines[at].after(60);
            for to in (0..4).filter(|to| *to != at) {
                deliver(&machines[at], folders[at].path(), folders[to].path());
            }
        }
    }
    let held: Vec<_> = machines
        .iter()
        .map(|machine| (machine.text(name), machine.conflicts().to_string()))
        .collect();
    let lost: Vec<_> = texts
        .iter()
        .filter(|text| {
            !held.iter().any(|(held, listed)| {
                held.as_ref() == Some(text) || listed.contains(&format!("\"{text}\""))
            })
        })
        .collect();
    (!lost.is_empty()).then(|| format!("lost {lost:?}, {held:?}: {}", log.join("; ")))
}

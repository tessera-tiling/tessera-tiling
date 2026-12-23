// SPDX-License-Identifier: Elastic-2.0
//! Three computers in any order, some with the version that writes format 1, with the faults of
//! a real computer: a script that cannot be read, a lost settings folder, an edit saved by an
//! editor right before an import, and an active profile.
use super::format_1::Former;
use super::losses::{monday_evening, monday_noon};
use super::*;

const KEYS: [&str; 3] = [
    "window-max-count",
    "window-margin-size",
    "window-minimum-width",
];
/// Sets two of the three settings, so its values show up in them when they travel.
const PROFILE: &str = "profiles:\n  - name: evening\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      window-max-count: 77\n      window-margin-size: 77\n";

fn script(index: usize) -> String {
    format!("layouts/own{index}.js")
}

/// The saved value of `key`; an explicit 0 is the built-in value, like an absent key.
fn saved(machine: &Machine, key: &str) -> Option<String> {
    machine
        .config_text()
        .lines()
        .find_map(|line| line.strip_prefix(&format!("{key}: ")).map(str::to_owned))
        .filter(|value| value != "0")
}

/// Saves `value` as an editor does: only the line of `key` changes.
fn save_in_editor(machine: &Machine, key: &str, value: Option<&str>) {
    let text = machine.config_text();
    let own = format!("{key}: ");
    let mut lines: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with(&own))
        .map(str::to_owned)
        .collect();
    lines.extend(value.map(|value| format!("{own}{value}")));
    std::fs::write(&machine.config_file, lines.join("\n") + "\n").unwrap();
}

/// A setting and a script have one computer that edits them, so each value of the end is the
/// last one of its owner, or a computer lists it as a conflict.
#[rstest::rstest]
fn no_order_of_versions_and_faults_loses_an_edit_in_silence(
    #[values(6, 11, 22, 25, 30, 40, 52, 56)] seed: u64,
) {
    let folders: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    let mut machines: Vec<Machine> = folders
        .iter()
        .map(|folder| Machine::new(folder.path(), "m", PROFILE))
        .collect();
    // The id breaks a tie between two snapshots; a fixed one repeats the order of a seed.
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
    let mut former: Vec<bool> = (0..3).map(|_| roll(2) == 0).collect();
    // The text that a computer had of the script of the next one, while it cannot read it.
    let mut unread = [None::<String>, None, None];
    let (mut want, mut scripts) = (vec![Some(None); 3], vec![Some(None); 3]);
    let mut log = vec![format!("seed {seed}, former {former:?}")];
    for step in 0..40_u64 {
        let at = roll(3);
        let op = roll(12);
        match op {
            0..=3 => {
                log.push(format!("{at} polls"));
                if former[at] {
                    Former::new(&machines[at], folders[at].path()).poll();
                    // That version replaces an edit when it reads an older snapshot of
                    // another one; such an entry has no owner until the next edit.
                    let value = saved(&machines[at], KEYS[at]);
                    want[at] = want[at].take().filter(|want| *want == value);
                    let text = machines[at].text(&script(at));
                    scripts[at] = scripts[at].take().filter(|want| *want == text);
                } else {
                    machines[at].after(60);
                }
            }
            4 | 5 => {
                let to = (at + 1 + roll(2)) % 3;
                log.push(format!("{at} reaches {to}"));
                deliver(&machines[at], folders[at].path(), folders[to].path());
            }
            // The running session does not read the edit; its next poll may import.
            6 | 7 => {
                let value = (roll(4) > 0).then(|| (100 + step).to_string());
                log.push(format!("{at} edits its setting to {value:?}"));
                if saved(&machines[at], KEYS[at]) != value {
                    save_in_editor(&machines[at], KEYS[at], value.as_deref());
                    want[at] = Some(value);
                }
            }
            8 => {
                let name = script(at);
                let text = (roll(4) > 0).then(|| format!("export default '{step}';"));
                log.push(format!("{at} edits its script to {text:?}"));
                let changed = machines[at].text(&name) != text;
                match &text {
                    Some(text) => machines[at].write(&name, text),
                    None => drop(std::fs::remove_file(machines[at].file(&name))),
                }
                if changed {
                    scripts[at] = Some(text);
                }
            }
            9 => {
                former[at] = !former[at];
                log.push(format!("{at} restarts, former {}", former[at]));
                if let (true, Some(text)) = (former[at], unread[at].take()) {
                    machines[at].write(&script((at + 1) % 3), &text);
                }
                if !former[at] {
                    let dir = sync_dir(machines[at].state.path());
                    machines[at].app.handle(Input::Reload).result.unwrap();
                    machines[at].app.open_sync(Some(dir));
                }
            }
            // The faults below are those that this version answers for.
            _ if former[at] => {}
            10 => {
                let machine = &mut machines[at];
                machine.app.handle(Input::Reload).result.unwrap();
                machine.after(60);
                if roll(2) == 0 {
                    log.push(format!("{at} loses its settings folder"));
                    std::fs::remove_file(&machine.config_file).unwrap();
                    let _ = std::fs::remove_dir_all(machine.file("layouts"));
                    machine.app.handle(Input::Reload).result.unwrap();
                    machine.after(60);
                } else if let (None, Some(text)) =
                    (&unread[at], machine.text(&script((at + 1) % 3)))
                {
                    log.push(format!("{at} cannot read the script of {}", (at + 1) % 3));
                    machine.write(&script((at + 1) % 3), &"x".repeat(300 * 1024));
                    unread[at] = Some(text);
                    machine.after(60);
                }
            }
            _ => {
                let evening = roll(2) == 0;
                log.push(format!("{at} evening {evening}"));
                if evening {
                    monday_evening(&mut machines[at]);
                } else {
                    monday_noon(&mut machines[at]);
                }
                machines[at].tick();
                let active = machines[at].app.config().window_margin_size == 77;
                assert!(active == evening, "the profile of the evening");
            }
        }
    }
    for (machine, former) in machines.iter_mut().zip(&mut former) {
        if std::mem::take(former) {
            let dir = sync_dir(machine.state.path());
            machine.app.open_sync(Some(dir));
        }
        machine.app.handle(Input::Reload).result.unwrap();
    }
    for _ in 0..4 {
        for (at, machine) in machines.iter_mut().enumerate() {
            machine.after(60);
            for to in (0..3).filter(|to| *to != at) {
                deliver(machine, folders[at].path(), folders[to].path());
            }
        }
    }
    let mut lost = Vec::new();
    let listed = |name: &str| {
        machines.iter().any(|machine| {
            let conflicts = machine.conflicts();
            let mut keys = conflicts.as_array().unwrap().iter();
            keys.any(|conflict| conflict["key"] == name)
        })
    };
    for (at, machine) in machines.iter().enumerate() {
        for owner in 0..3 {
            let held = saved(machine, KEYS[owner]);
            let value = &want[owner];
            if value.as_ref().is_some_and(|value| *value != held) && !listed(KEYS[owner]) {
                lost.push(format!("{at} holds {held:?}, {owner} saved {value:?}"));
            }
            let (name, text) = (script(owner), &scripts[owner]);
            if owner == (at + 1) % 3 && unread[at].is_some() {
                continue;
            }
            let held = machine.text(&name);
            if text.as_ref().is_some_and(|text| *text != held) && !listed(&name) {
                lost.push(format!("{at} holds {held:?}, {owner} saved {text:?}"));
            }
        }
    }
    let kept: Vec<_> = machines
        .iter()
        .map(|machine| (machine.config_text(), machine.conflicts().to_string()))
        .collect();
    assert!(lost.is_empty(), "{lost:#?}\n{kept:#?}\n{}", log.join("; "));
}

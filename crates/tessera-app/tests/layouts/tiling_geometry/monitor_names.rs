// SPDX-License-Identifier: GPL-3.0-or-later
//! The entries of a monitor in the configuration, when its key changes while Tessera runs or
//! between two starts.

use super::common::*;
use super::monitor;
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};
use tessera_backend::{BackendEvent, EdidIdentity, Snapshot};
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};

const INDEPENDENT: &str = "layouts: [tall, wide, column]\nindependent-layouts-per-output: true\n";
const FIRST: &str = "abc-0001-00000007";
const SECOND: &str = "abc-0002-00000008";

/// Two outputs, `A` and `B`, with these monitors.
fn desk(a: Option<EdidIdentity>, b: Option<EdidIdentity>) -> Snapshot {
    let mut desk = snapshot();
    desk.outputs[0].identity = a;
    desk.outputs[1].identity = b;
    desk
}

/// A session on `desk`. The fake desktop places every window as Tessera asks, so no window seems
/// to refuse its size.
fn open(config: &str, desk: Snapshot) -> Fixture {
    let mut f = fixture_with(config, Some(desk));
    *f.shared.apply_frames.lock().unwrap() = true;
    f.session.handle(Input::Start).result.unwrap();
    f
}

fn restart(f: &mut Fixture) {
    f.session = reopen(&f.config, &f.shared);
    f.session.handle(Input::Start).result.unwrap();
}

fn report(f: &mut Fixture, mut desk: Snapshot) {
    let before = f.shared.inventory.lock().unwrap().take().unwrap();
    for window in &mut desk.windows {
        if let Some(before) = before.window(window.window)
            && before.output == window.output
        {
            (window.frame, window.client) = (before.frame, before.client);
        }
    }
    *f.shared.inventory.lock().unwrap() = Some(desk);
    f.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    f.session.handle(Input::Tick).result.unwrap();
}

fn layout_on(f: &Fixture, output: &str) -> LayoutId {
    let output = output_id(&f.session, output);
    f.session.state().effective(Some(output)).layout()
}

fn pick(f: &mut Fixture, output: &str, layout: LayoutId) {
    choose(f, output, layout).unwrap();
}

fn choose(f: &mut Fixture, output: &str, layout: LayoutId) -> Result<(), tessera_app::AppError> {
    let output = output_id(&f.session, output);
    let answer = f.handle(Input::Command(Command::OnOutput {
        output,
        command: Box::new(Command::SelectLayout(layout)),
    }));
    answer.map(drop)
}

/// Lets the save delay pass on the one clock of the test.
fn save_when_due(f: &mut Fixture) {
    let known = f.shared.clock.lock().unwrap().clone();
    let clock = known.unwrap_or_else(|| f.manual_clock());
    f.session.set_clock(Box::new(clock.clone()));
    clock.advance(tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY);
    f.tick();
}

/// The layout that the file has under each of `keys`.
fn stored<const N: usize>(f: &mut Fixture, keys: [&str; N]) -> [Option<LayoutId>; N] {
    save_when_due(f);
    let (config, _) = tessera_config::load_config(&f.config).unwrap();
    keys.map(|key| config.output_layouts().get(key).copied())
}

#[test]
fn a_choice_goes_under_the_new_key_and_the_old_entry_stays() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  A: column\n");
    let mut f = open(&config, desk(monitor(1, 7), None));
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);

    pick(&mut f, "A", LayoutId::Wide);
    assert_eq!(
        stored(&mut f, [FIRST, "A"]),
        [Some(LayoutId::Wide), Some(LayoutId::Column)]
    );

    restart(&mut f);
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
}

#[test]
fn an_edid_that_arrives_late_brings_the_saved_layout_of_the_monitor() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  {FIRST}: column\n");
    let mut f = open(&config, desk(None, None));
    assert_eq!(layout_on(&f, "A"), LayoutId::Tall);

    report(&mut f, desk(monitor(1, 7), None));
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);
    assert_eq!(stored(&mut f, [FIRST]), [Some(LayoutId::Column)]);
}

#[test]
fn another_monitor_on_the_same_port_shows_its_own_layout() {
    let config =
        format!("{INDEPENDENT}tessera-output-layouts:\n  {FIRST}: column\n  {SECOND}: wide\n");
    let mut f = open(&config, desk(monitor(1, 7), None));
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);

    report(&mut f, desk(monitor(2, 8), None));
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
    assert_eq!(
        stored(&mut f, [FIRST, SECOND]),
        [Some(LayoutId::Column), Some(LayoutId::Wide)]
    );
}

/// The same monitors are connected, so nothing is taken from the set stored under their new name.
#[test]
fn an_edid_that_arrives_late_is_no_other_set_of_monitors() {
    let sets = format!(
        "topology-profiles:\n  {FIRST}+port-b: {{ gap: 40, layout-memory: global, scope: active-output }}\n"
    );
    let mut f = open(
        &format!("{INDEPENDENT}window-margin-size: 6\n{sets}"),
        desk(None, None),
    );
    let policy = |f: &Fixture| {
        let policy = &f.session.state().policy;
        let size = policy.window_frame_margins.size;
        (size, policy.layout_memory, policy.scope)
    };
    let before = policy(&f);
    assert_eq!(before.0, 6);
    std::fs::write(f.config.with_file_name("sets.yml"), sets).unwrap();

    report(&mut f, desk(monitor(1, 7), None));
    assert_eq!(policy(&f), before);
    f.session.save().unwrap();
    let (config, _) = tessera_config::load_config(&f.config).unwrap();
    let (stored, _) = tessera_config::load_config(&f.config.with_file_name("sets.yml")).unwrap();
    assert_eq!(
        config.extra.get("topology-profiles"),
        stored.extra.get("topology-profiles")
    );
}

/// Both ports of a laptop, used one after the other for the same monitor.
#[test]
fn a_monitor_that_comes_back_to_its_port_shows_the_layout_chosen_on_the_other_one() {
    let alone = |away: usize| {
        let mut desk = desk(monitor(1, 7), monitor(1, 7));
        let gone = desk.outputs.remove(away).output;
        let here = desk.outputs[0].output;
        for window in &mut desk.windows {
            if window.output == Some(gone) {
                window.output = Some(here);
            }
        }
        desk
    };
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  {FIRST}: column\n");
    let mut f = open(&config, alone(1));
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);

    report(&mut f, alone(0));
    assert_eq!(layout_on(&f, "B"), LayoutId::Column);
    pick(&mut f, "B", LayoutId::Wide);

    report(&mut f, alone(1));
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
    pick(&mut f, "A", LayoutId::Tall);
    pick(&mut f, "A", LayoutId::Wide);
    assert_eq!(stored(&mut f, [FIRST]), [Some(LayoutId::Wide)]);
}

#[test]
fn an_equal_monitor_that_connects_changes_the_key_and_not_the_layout() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  {FIRST}: column\n");
    let mut f = open(&config, desk(monitor(1, 7), None));
    pick(&mut f, "A", LayoutId::Wide);

    report(&mut f, desk(monitor(1, 7), monitor(1, 7)));
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
    assert_eq!(
        stored(&mut f, [&format!("{FIRST}-a")]),
        [Some(LayoutId::Wide)]
    );

    restart(&mut f);
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
}

/// An equal monitor connects, leaves and connects again. The entry `A` is from an earlier build.
#[test]
fn an_old_entry_never_wins_while_an_equal_monitor_comes_and_goes() {
    let alone = || desk(monitor(1, 7), None);
    let both = || desk(monitor(1, 7), monitor(1, 7));
    let with_port = format!("{FIRST}-a");
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  A: column\n");
    let mut f = open(&config, alone());
    pick(&mut f, "A", LayoutId::Wide);

    report(&mut f, both());
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
    pick(&mut f, "A", LayoutId::Row);

    report(&mut f, alone());
    assert_eq!(layout_on(&f, "A"), LayoutId::Row);
    assert_eq!(stored(&mut f, [FIRST]), [Some(LayoutId::Row)]);
    pick(&mut f, "A", LayoutId::Wide);

    report(&mut f, both());
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
    assert_eq!(
        stored(&mut f, [&with_port, "A"]),
        [Some(LayoutId::Wide), Some(LayoutId::Column)]
    );

    for desk in [both(), alone()] {
        *f.shared.inventory.lock().unwrap() = Some(desk);
        restart(&mut f);
        assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
    }
}

/// An editor changes the entry `A` before Tessera has written the one under the key.
#[test]
fn an_edit_of_the_old_entry_wins_over_the_value_read_from_it_before() {
    let file = |layout: &str| format!("{INDEPENDENT}tessera-output-layouts:\n  A: {layout}\n");
    let mut f = open(&file("column"), desk(monitor(1, 7), None));
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);

    std::fs::write(&f.config, file("wide")).unwrap();
    f.session.save().unwrap();
    let (config, _) = tessera_config::load_config(&f.config).unwrap();
    assert_eq!(config.output_layouts().get(FIRST), Some(&LayoutId::Wide));
}

#[test]
fn a_broken_file_is_left_alone_when_an_equal_monitor_connects() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  {FIRST}: column\n");
    let mut f = open(&config, desk(monitor(1, 7), None));
    pick(&mut f, "A", LayoutId::Wide);
    save_when_due(&mut f);
    let good = std::fs::read_to_string(&f.config).unwrap();
    let broken = "layouts: ]\n";
    std::fs::write(&f.config, broken).unwrap();

    report(&mut f, desk(monitor(1, 7), monitor(1, 7)));
    save_when_due(&mut f);
    assert_eq!(std::fs::read_to_string(&f.config).unwrap(), broken);
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);

    std::fs::write(&f.config, good).unwrap();
    pick(&mut f, "B", LayoutId::Row);
    assert_eq!(
        stored(&mut f, [&format!("{FIRST}-a"), &format!("{FIRST}-b")]),
        [Some(LayoutId::Wide), Some(LayoutId::Row)]
    );
}

/// The value of a profile applies to the monitor on the port that it names, and stays out of the
/// file.
#[test]
fn a_profile_that_names_the_port_gives_the_monitor_back_its_own_layout() {
    let profile = "profiles:\n  - name: evening\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      output-layouts: { A: column }\n";
    let config = format!(
        "{INDEPENDENT}per-workspace-layouts: false\ntessera-output-layouts:\n  {FIRST}: wide\n{profile}"
    );
    let mut f = open(&config, desk(monitor(1, 7), None));
    let clock = std::sync::Arc::new(FakeWallClock::default());
    let monday = |hour| {
        Fact::Known(LocalTime {
            day: Weekday::Mon,
            minute: LocalMinute::from_hm(hour, 0).unwrap(),
        })
    };
    clock.set(monday(19));
    f.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
    f.tick();
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);

    pick(&mut f, "B", LayoutId::Row);
    assert_eq!(
        stored(&mut f, [FIRST, "A", "port-b"]),
        [Some(LayoutId::Wide), None, Some(LayoutId::Row)]
    );
    clock.set(monday(23));
    f.tick();
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
}

/// Another monitor connects in the same step in which the desktop gives the active workspace
/// another number: the splits of the monitor before must not go over the ones of the new one.
#[test]
fn another_monitor_keeps_its_splits_when_a_workspace_gets_another_number() {
    let named = |mut desk: Snapshot, keys: [&str; 3]| {
        desk.workspace_keys = keys.map(str::to_owned).into();
        desk.workspace = desk.workspaces[keys.iter().position(|key| *key == "home").unwrap()];
        desk
    };
    let config = format!(
        "{INDEPENDENT}tessera-workspace-layouts:\n  \"1\":\n    layout: bsp\n    outputs: {{ {FIRST}: bsp, {SECOND}: bsp }}\n    bsp-splits: {{ {FIRST}: [300], {SECOND}: [700] }}\n"
    );
    let first = named(desk(monitor(1, 7), None), ["old", "home", "last"]);
    let mut f = open(&config, first);
    report(
        &mut f,
        named(desk(monitor(2, 8), None), ["home", "last", "old"]),
    );
    save_when_due(&mut f);
    let (saved, _) = tessera_config::load_config(&f.config).unwrap();
    let splits = saved.bsp_splits(0);
    assert_eq!(splits.get(SECOND), Some(&vec![700]), "{splits:?}");
    assert_eq!(splits.get(FIRST), Some(&vec![300]), "{splits:?}");
}

/// What the test knows of the layout on an output: a chosen one is also in the file.
#[derive(Clone, Copy, Debug)]
struct Shown {
    layout: LayoutId,
    chosen: bool,
}

/// Monitors come, go, change ports and get an equal one, the active workspace changes its number,
/// layouts are chosen and Tessera restarts, in 200 fixed orders. A monitor always has the layout
/// that was chosen last for it. The one exception: an equal monitor that connects, because no
/// system tells which of the two it is.
#[test]
fn a_monitor_has_its_last_chosen_layout_in_every_order_of_events() {
    for seed in 0..200 {
        follow(seed);
    }
}

fn follow(seed: u64) {
    const LAYOUTS: [LayoutId; 4] = [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Row,
    ];
    let mut random = seed + 1;
    let mut below = |limit: u64| {
        random = random
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (random >> 33) % limit
    };
    let see = |ports: [Option<u32>; 2], swapped: bool| {
        let known = |port: Option<u32>| port.and_then(|product| monitor(product, 1));
        let mut desk = desk(known(ports[0]), known(ports[1]));
        let present = desk.outputs[usize::from(ports[0].is_none())].output;
        let gone: Vec<_> = [0, 1]
            .into_iter()
            .filter(|port| ports[*port].is_none())
            .map(|port| desk.outputs[port].output)
            .collect();
        desk.outputs.retain(|output| !gone.contains(&output.output));
        for window in &mut desk.windows {
            if window.output.is_some_and(|output| gone.contains(&output)) {
                window.output = Some(present);
            }
        }
        let keys = if swapped {
            ["other", "home", "last"]
        } else {
            ["home", "other", "last"]
        };
        desk.workspace_keys = keys.map(str::to_owned).into();
        desk.workspace = desk.workspaces[usize::from(swapped)];
        for window in &mut desk.windows {
            window.membership = desk.workspace.into();
        }
        desk
    };
    let mut ports = [Some(1), None];
    let mut swapped = false;
    let mut shown: [Option<Shown>; 2] = [None, None];
    let mut away = std::collections::BTreeMap::new();
    let mut steps = vec![format!("seed {seed}: start {ports:?}")];
    let mut f = open(INDEPENDENT, see(ports, swapped));
    for _ in 0..12 {
        let before = ports;
        match below(8) {
            0..=3 => {
                let port = below(2) as usize;
                ports[port] = [None, Some(1), Some(2)][below(3) as usize];
                if ports == [None, None] {
                    ports[1 - port] = Some(1 + below(2) as u32);
                }
                // Both happen in one step when a laptop wakes on another desk.
                swapped ^= below(2) == 0;
                report(&mut f, see(ports, swapped));
            }
            4 => {
                ports.swap(0, 1);
                report(&mut f, see(ports, swapped));
            }
            5 => {
                save_when_due(&mut f);
                restart(&mut f);
                shown = shown.map(|it| it.filter(|it| it.chosen));
            }
            _ => {
                let port = below(2) as usize;
                if ports[port].is_some() {
                    let layout = LAYOUTS[below(4) as usize];
                    let chosen = choose(&mut f, ["A", "B"][port], layout);
                    assert!(chosen.is_ok(), "port {port}: {chosen:?} {steps:#?}");
                    shown[port] = Some(Shown {
                        layout,
                        chosen: true,
                    });
                }
            }
        }
        steps.push(format!("{ports:?} swapped {swapped}, known {shown:?}"));
        let twins = ports[0] == ports[1];
        for port in 0..2 {
            let Some(id) = ports[port] else {
                shown[port] = None;
                continue;
            };
            if before[port] != ports[port] {
                shown[port] = away.get(&id).copied().filter(|_| !twins);
            }
            let layout = layout_on(&f, ["A", "B"][port]);
            if let Some(known) = shown[port] {
                assert_eq!(layout, known.layout, "port {port}: {steps:#?}");
            }
            shown[port].get_or_insert(Shown {
                layout,
                chosen: false,
            });
        }
        for port in 0..2 {
            if let Some(id) = ports[port] {
                let known = shown[port].filter(|it| it.chosen && !twins);
                match known {
                    Some(known) => away.insert(id, known),
                    None => away.remove(&id),
                };
            }
        }
    }
}

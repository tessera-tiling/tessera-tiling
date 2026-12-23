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

fn report(f: &mut Fixture, desk: Snapshot) {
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
    let output = output_id(&f.session, output);
    f.handle(Input::Command(Command::OnOutput {
        output,
        command: Box::new(Command::SelectLayout(layout)),
    }))
    .unwrap();
}

/// The layout that the file has under each of `keys`.
fn stored<const N: usize>(f: &mut Fixture, keys: [&str; N]) -> [Option<LayoutId>; N] {
    f.write_scheduled_save();
    let (config, _) = tessera_config::load_config(&f.config).unwrap();
    keys.map(|key| config.output_layouts().get(key).copied())
}

#[test]
fn a_choice_goes_under_the_new_key_and_the_old_entry_stays() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  A: column\n");
    let mut f = fixture_with(&config, Some(desk(monitor(1, 7), None)));
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);

    pick(&mut f, "A", LayoutId::Wide);
    assert_eq!(
        stored(&mut f, [FIRST, "A"]),
        [Some(LayoutId::Wide), Some(LayoutId::Column)]
    );

    f.session = reopen(&f.config, &f.shared);
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
}

#[test]
fn an_edid_that_arrives_late_brings_the_saved_layout_of_the_monitor() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  {FIRST}: column\n");
    let mut f = fixture_with(&config, Some(desk(None, None)));
    assert_eq!(layout_on(&f, "A"), LayoutId::Tall);

    report(&mut f, desk(monitor(1, 7), None));
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);
    assert_eq!(stored(&mut f, [FIRST]), [Some(LayoutId::Column)]);
}

#[test]
fn another_monitor_on_the_same_port_shows_its_own_layout() {
    let config =
        format!("{INDEPENDENT}tessera-output-layouts:\n  {FIRST}: column\n  {SECOND}: wide\n");
    let mut f = fixture_with(&config, Some(desk(monitor(1, 7), None)));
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
    let mut f = fixture_with(
        &format!("{INDEPENDENT}window-margin-size: 6\n{sets}"),
        Some(desk(None, None)),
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
    let mut f = fixture_with(&config, Some(alone(1)));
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
    let mut f = fixture_with(&config, Some(desk(monitor(1, 7), None)));
    pick(&mut f, "A", LayoutId::Wide);

    report(&mut f, desk(monitor(1, 7), monitor(1, 7)));
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
    assert_eq!(
        stored(&mut f, [&format!("{FIRST}-a")]),
        [Some(LayoutId::Wide)]
    );

    f.session = reopen(&f.config, &f.shared);
    assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
}

/// An equal monitor connects, leaves and connects again. The entry `A` is from an earlier build.
#[test]
fn an_old_entry_never_wins_while_an_equal_monitor_comes_and_goes() {
    let alone = || desk(monitor(1, 7), None);
    let both = || desk(monitor(1, 7), monitor(1, 7));
    let with_port = format!("{FIRST}-a");
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  A: column\n");
    let mut f = fixture_with(&config, Some(alone()));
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
        f.session = reopen(&f.config, &f.shared);
        assert_eq!(layout_on(&f, "A"), LayoutId::Wide);
    }
}

/// An editor changes the entry `A` before Tessera has written the one under the key.
#[test]
fn an_edit_of_the_old_entry_wins_over_the_value_read_from_it_before() {
    let file = |layout: &str| format!("{INDEPENDENT}tessera-output-layouts:\n  A: {layout}\n");
    let mut f = fixture_with(&file("column"), Some(desk(monitor(1, 7), None)));
    assert_eq!(layout_on(&f, "A"), LayoutId::Column);

    std::fs::write(&f.config, file("wide")).unwrap();
    f.session.save().unwrap();
    let (config, _) = tessera_config::load_config(&f.config).unwrap();
    assert_eq!(config.output_layouts().get(FIRST), Some(&LayoutId::Wide));
}

#[test]
fn a_broken_file_is_left_alone_when_an_equal_monitor_connects() {
    let config = format!("{INDEPENDENT}tessera-output-layouts:\n  {FIRST}: column\n");
    let mut f = fixture_with(&config, Some(desk(monitor(1, 7), None)));
    pick(&mut f, "A", LayoutId::Wide);
    f.write_scheduled_save();
    let good = std::fs::read_to_string(&f.config).unwrap();
    let broken = "layouts: ]\n";
    std::fs::write(&f.config, broken).unwrap();

    report(&mut f, desk(monitor(1, 7), monitor(1, 7)));
    f.write_scheduled_save();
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
    let mut f = fixture_with(&config, Some(desk(monitor(1, 7), None)));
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

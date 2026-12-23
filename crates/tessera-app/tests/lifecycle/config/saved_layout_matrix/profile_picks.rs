// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn picked(areas: bool, independent: bool) -> (Fixture, std::sync::Arc<FakeWallClock>) {
    let pins = if independent {
        (
            "output-layouts: { A: wide, B: wide }",
            "output-layouts: { A: column }",
        )
    } else {
        ("layouts: [wide]", "layouts: [column]")
    };
    let config = format!(
        "{}  - name: morning\n    when:\n      time: {{ days: [mon], from: \"08:00\", to: \"12:00\" }}\n    set:\n      {}\n",
        base(areas, independent).replace("window-margin-size: 5", pins.0),
        pins.1
    );
    let mut fx = started(&config, 0, false);
    fx.session = restart(&fx);
    let wall = std::sync::Arc::new(FakeWallClock::default());
    wall.set(at(19));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(wall.clone())));
    fx.handle(Input::Tick).unwrap();
    let a = output_id(&fx.session, "A");
    assert_eq!(fx.session.state().effective(Some(a)).layout(), Wide);
    fx.handle(Input::Preferences(P::OnOutput {
        output: a.raw(),
        change: Box::new(P::SelectLayout(Tall)),
    }))
    .unwrap();
    assert_eq!(fx.session.state().effective(Some(a)).layout(), Tall);
    fx.write_scheduled_save();
    (fx, wall)
}

#[rstest]
fn reload_keeps_the_pick_over_a_profile(
    #[values(false, true)] areas: bool,
    #[values(false, true)] independent: bool,
) {
    let (mut fx, _) = picked(areas, independent);
    for _ in 0..2 {
        fx.handle(Input::Reload).unwrap();
        assert_eq!(
            fx.session.active_profile().map(|p| p.as_str()),
            Some("evening")
        );
        let shown = |name| {
            fx.session
                .state()
                .effective(Some(output_id(&fx.session, name)))
                .layout()
        };
        assert_eq!(shown("A"), Tall);
        if independent {
            assert_eq!(shown("B"), Wide);
        }
        let (file, _) = tessera_config::load_config(&fx.config).unwrap();
        let saved = match (areas, independent) {
            (true, true) => file.workspace_output_layout_entries(0)["port-a"].layout,
            (true, false) => file.workspace_layout_entries()[&0].layout,
            (false, true) => file.output_layout_entries()["port-a"].layout,
            (false, false) => file.active_layout().unwrap(),
        };
        assert_eq!(saved, Tall);
    }
}

#[rstest]
fn the_next_profile_supersedes_the_pick(
    #[values(false, true)] areas: bool,
    #[values(false, true)] independent: bool,
) {
    let (mut fx, wall) = picked(areas, independent);
    fx.handle(Input::Reload).unwrap();
    assert_eq!(
        fx.session.active_profile().map(|p| p.as_str()),
        Some("evening")
    );
    wall.set(at(9));
    fx.handle(Input::Tick).unwrap();
    let a = output_id(&fx.session, "A");
    let entry = fx.session.state().effective(Some(a));
    assert_eq!(entry.layout(), Column);
    assert_eq!(entry.user().layout(), Tall);
}

#[test]
fn a_monitor_without_an_entry_inherits_the_global_layout_on_docking() {
    let config = format!(
        "{}active-layout: wide\ntopology-profiles:\n  A+B: {{ gap: 12, layout-memory: global, main-pane-ratio: 0.7 }}\n",
        base(true, true)
    );
    let mut fx = fixture_with(&config, Some(without_b(snapshot())));
    let alone = without_b(beside_b(&fx, 1, false));
    *fx.shared.inventory.lock().unwrap() = Some(alone);
    start(&mut fx.session);
    let clock = fx.manual_clock();
    monitor_set(&mut fx, &clock, 1, true);
    let b = output_id(&fx.session, "B");
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::Global
    );
    assert_eq!(fx.session.state().effective(Some(b)).layout(), Wide);
}

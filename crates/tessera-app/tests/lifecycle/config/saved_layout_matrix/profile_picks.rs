// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn evening(
    areas: bool,
    independent: bool,
    access: tessera_app::LicenseState,
) -> (Fixture, std::sync::Arc<FakeWallClock>) {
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
    fx.session = restart_with_access(&fx, access);
    fx.session.with_feature_access(pro());
    let wall = std::sync::Arc::new(FakeWallClock::default());
    wall.set(at(19));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(wall.clone())));
    fx.handle(Input::Tick).unwrap();
    let a = output_id(&fx.session, "A");
    assert_eq!(fx.session.state().effective(Some(a)).layout(), Wide);
    (fx, wall)
}

fn picked(areas: bool, independent: bool) -> (Fixture, std::sync::Arc<FakeWallClock>) {
    let (mut fx, wall) = evening(areas, independent, pro());
    let a = output_id(&fx.session, "A");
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

/// Writes `layout` into the file, in the entry that the session reads for A.
fn edit_the_layout_of_a(
    fx: &Fixture,
    areas: bool,
    independent: bool,
    layout: LayoutId,
    ratio: Option<f64>,
) {
    let (mut file, _) = tessera_config::load_config(&fx.config).unwrap();
    let mut edit = tessera_config::WorkspaceLayoutEntry::plain(layout);
    edit.main_pane_ratio = ratio;
    match (areas, independent) {
        (true, true) => file.set_workspace_output_layout_entry(0, "port-a", edit),
        (true, false) => file.set_workspace_layout_entry(0, edit),
        (false, true) => file.set_output_layout_entry("port-a", edit),
        (false, false) => {
            let mut prefs = file.preferences().unwrap();
            layout.key().clone_into(&mut prefs.active_layout);
            file.set_preferences(&prefs).unwrap();
            file.set_every_output_entry(edit)
        }
    }
    .unwrap();
    tessera_config::save_config(&fx.config, &file).unwrap();
}

#[rstest]
#[case::layout(LayoutId::Grid, None)]
#[case::size(Tall, Some(0.63))]
fn reload_uses_the_edited_pick_even_after_the_next_save(
    #[values(false, true)] areas: bool,
    #[values(false, true)] independent: bool,
    #[case] layout: LayoutId,
    #[case] ratio: Option<f64>,
) {
    let (mut fx, _) = picked(areas, independent);
    edit_the_layout_of_a(&fx, areas, independent, layout, ratio);
    fx.handle(Input::Reload).unwrap();
    let a = output_id(&fx.session, "A");
    let entry = fx.session.state().effective(Some(a));
    assert!(!entry.shows_profile_layout());
    assert_eq!(entry.layout(), layout);
    assert_eq!(entry.options.main_pane_ratio, ratio.unwrap_or(0.5));
    fx.write_scheduled_save();
    let reopened = restart(&fx);
    let saved = reopened.state().effective(Some(output_id(&reopened, "A")));
    assert_eq!(saved.layout(), layout);
    assert_eq!(saved.options.main_pane_ratio, ratio.unwrap_or(0.5));
}

#[rstest]
fn reload_flushes_a_pending_pick_with_or_without_a_profile(
    #[values(false, true)] areas: bool,
    #[values(false, true)] independent: bool,
    #[values(false, true)] profile: bool,
) {
    let (mut fx, _) = picked(areas, independent);
    if !profile {
        fx.session = restart(&fx);
    }
    let a = output_id(&fx.session, "A");
    fx.handle(Input::Preferences(P::OnOutput {
        output: a.raw(),
        change: Box::new(P::SelectLayout(LayoutId::Grid)),
    }))
    .unwrap();
    fx.handle(Input::Reload).unwrap();
    assert_eq!(
        fx.session.state().effective(Some(a)).layout(),
        LayoutId::Grid
    );
    assert_eq!(
        restart(&fx).state().effective(Some(a)).layout(),
        LayoutId::Grid
    );
}

#[rstest]
fn a_script_pick_survives_reload_until_the_next_profile(
    #[values(false, true)] areas: bool,
    #[values(false, true)] independent: bool,
) {
    let (mut fx, wall) = evening(areas, independent, pro());
    let a = output_id(&fx.session, "A");
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    fx.write_scheduled_save();
    for _ in 0..2 {
        fx.handle(Input::Reload).unwrap();
        let script = fx.session.custom_layout_of(Some(a)).unwrap();
        assert_eq!(script.key, "spiral");
    }
    wall.set(at(9));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.custom_layout_of(Some(a)).is_none());
    assert_eq!(fx.session.state().effective(Some(a)).layout(), Column);
    fx.handle(Input::Reload).unwrap();
    assert!(fx.session.custom_layout_of(Some(a)).is_none());
    assert_eq!(fx.session.state().effective(Some(a)).layout(), Column);
}

#[test]
fn reload_without_the_custom_layout_right_suspends_the_script_pick() {
    let (mut fx, _) = evening(true, true, free());
    let a = output_id(&fx.session, "A");
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    assert!(fx.session.custom_layout_of(Some(a)).is_some());
    fx.write_scheduled_save();
    fx.handle(Input::Reload).unwrap();
    assert!(fx.session.custom_layout_of(Some(a)).is_none());
}

/// With no layouts restored on launch, a script is only in the session.
fn spiral_only_in_the_session(
    profile: &str,
    independent: bool,
) -> (Fixture, tessera_core::OutputId) {
    let config = format!(
        "restore-layouts-on-launch: false\n{}",
        base(false, independent).replace("window-margin-size: 5", profile)
    );
    let mut fx = started(&config, 0, false);
    fx.session = restart(&fx);
    fx.session.with_feature_access(pro());
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    let a = output_id(&fx.session, "A");
    assert!(fx.session.custom_layout_of(Some(a)).is_some());
    (fx, a)
}

pub(super) fn follow_profiles_at(fx: &mut Fixture, hour: u8) -> std::sync::Arc<FakeWallClock> {
    let wall = std::sync::Arc::new(FakeWallClock::default());
    wall.set(at(hour));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(wall.clone())));
    fx.handle(Input::Tick).unwrap();
    wall
}

#[rstest]
#[case::cycle("layouts: [wide]", Wide, false)]
#[case::cycle_on_each_monitor("layouts: [wide]", Wide, true)]
#[case::monitor("layouts: [wide]\n      output-layouts: { A: column }", Column, true)]
fn a_script_waits_beneath_the_next_profile(
    #[case] profile: &str,
    #[case] layout: LayoutId,
    #[case] independent: bool,
) {
    let (mut fx, a) = spiral_only_in_the_session(profile, independent);
    let wall = follow_profiles_at(&mut fx, 19);
    assert!(fx.session.custom_layout_of(Some(a)).is_none());
    assert_eq!(fx.session.state().effective(Some(a)).layout(), layout);

    wall.set(at(9));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.active_profile().is_none());
    assert_eq!(fx.session.custom_layout_of(Some(a)).unwrap().key, "spiral");
}

#[rstest]
fn a_script_over_a_profile_survives_a_reload_without_the_file(
    #[values(false, true)] independent: bool,
) {
    let (mut fx, a) = spiral_only_in_the_session("layouts: [wide]", independent);
    follow_profiles_at(&mut fx, 19);
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    fx.handle(Input::Reload).unwrap();
    assert_eq!(fx.session.custom_layout_of(Some(a)).unwrap().key, "spiral");
}

#[test]
fn a_pick_over_a_profile_survives_one_shared_layout() {
    let (mut fx, _) = picked(false, true);
    for mode in [
        ArrangementMode::Shared,
        ArrangementMode::IndependentPerOutput,
    ] {
        fx.handle(Input::Command(Command::SelectArrangement(mode)))
            .unwrap();
    }
    let shown = |name| {
        let output = output_id(&fx.session, name);
        fx.session.state().effective(Some(output)).layout()
    };
    assert_eq!(shown("A"), Tall);
    assert_eq!(shown("B"), Wide);
}

#[rstest]
fn reload_shows_an_edited_layout_over_the_script_in_use(
    #[values(false, true)] areas: bool,
    #[values(false, true)] independent: bool,
) {
    let mut fx = started(&base(areas, independent), 0, false);
    fx.session = restart(&fx);
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    fx.write_scheduled_save();
    let a = output_id(&fx.session, "A");
    assert!(fx.session.custom_layout_of(Some(a)).is_some());

    edit_the_layout_of_a(&fx, areas, independent, Wide, None);
    fx.handle(Input::Reload).unwrap();
    assert!(fx.session.custom_layout_of(Some(a)).is_none());
    assert_eq!(fx.session.state().effective(Some(a)).layout(), Wide);
    fx.write_scheduled_save();
    let reopened = restart(&fx);
    assert!(reopened.stored_custom_key(Some(a)).is_none());
    assert_eq!(reopened.state().effective(Some(a)).layout(), Wide);
}

#[path = "profile_picks/monitor_choices.rs"]
mod monitor_choices;

// SPDX-License-Identifier: GPL-3.0-or-later
//! A context profile with a layout for one monitor while all monitors share one layout, which is
//! the default.

use super::profile_picks::follow_profiles_at;
use super::*;

/// The windows and the settings of a session where all monitors share `tall`. The profile, from
/// 18:00 to 23:00, gives A the layout `wide`. The session starts with these monitors, because a
/// profile waits after a monitor change, and with a licence that a reload finds again.
fn session(areas: bool, monitors: usize) -> Fixture {
    let config = base(areas, false)
        .replace("independent-layouts-per-output: false\n", "")
        .replace("window-margin-size: 5", "output-layouts: { A: wide }");
    let mut fx = fixture_with(&config, Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    let both = beside_b(&fx, 0, false);
    let desk = if monitors == 1 { without_b(both) } else { both };
    *fx.shared.inventory.lock().unwrap() = Some(desk);
    fx.session = restart(&fx);
    fx.write_scheduled_save();
    fx
}

fn profile(fx: &Fixture) -> Option<&str> {
    fx.session.active_profile().map(|profile| profile.as_str())
}

/// The layout on each monitor.
fn layouts(fx: &Fixture) -> Vec<LayoutId> {
    let state = fx.session.state();
    let outputs = state.tiled_outputs().into_iter();
    outputs
        .map(|output| state.effective(Some(output)).layout())
        .collect()
}

fn frames(fx: &Fixture, monitor: &str) -> Vec<tessera_core::geometry::Rect> {
    let state = fx.session.state();
    let placements = state.placements_for_output(output_id(&fx.session, monitor));
    placements.unwrap().iter().map(|it| it.frame).collect()
}

fn text(fx: &Fixture) -> String {
    std::fs::read_to_string(&fx.config).unwrap()
}

fn on_a(fx: &Fixture, command: Command) -> Input {
    Input::Command(Command::OnOutput {
        output: output_id(&fx.session, "A"),
        command: Box::new(command),
    })
}

#[rstest]
#[case::one_monitor(1, &[Wide], &[Tall])]
#[case::two_monitors(2, &[Wide, Tall], &[Tall, Tall])]
fn the_layout_shows_only_while_the_profile_is_active(
    #[values(false, true)] areas: bool,
    #[case] monitors: usize,
    #[case] during: &[LayoutId],
    #[case] after: &[LayoutId],
) {
    let mut fx = session(areas, monitors);
    let saved = text(&fx);
    let before = frames(&fx, "A");
    assert_eq!(layouts(&fx), after);

    let wall = follow_profiles_at(&mut fx, 19);
    assert_eq!(profile(&fx), Some("evening"));
    assert_eq!(layouts(&fx), during);
    assert_ne!(frames(&fx, "A"), before);
    assert_eq!(
        fx.session.state().policy.arrangement,
        ArrangementMode::Shared
    );
    fx.write_scheduled_save();
    assert_eq!(text(&fx), saved);

    wall.set(at(12));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.active_profile().is_none());
    assert_eq!(layouts(&fx), after);
    assert_eq!(frames(&fx, "A"), before);
    fx.write_scheduled_save();
    assert_eq!(text(&fx), saved);
}

#[rstest]
fn a_restart_during_the_profile_keeps_the_layout_of_the_user(#[values(false, true)] areas: bool) {
    let mut fx = session(areas, 2);
    let saved = text(&fx);
    follow_profiles_at(&mut fx, 19);
    fx.session = restart(&fx);

    let wall = follow_profiles_at(&mut fx, 19);
    assert_eq!(layouts(&fx), [Wide, Tall]);
    fx.handle(Input::Reload).unwrap();
    assert_eq!(layouts(&fx), [Wide, Tall]);
    wall.set(at(12));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(layouts(&fx), [Tall, Tall]);
    fx.write_scheduled_save();
    assert_eq!(text(&fx), saved);
}

#[rstest]
fn a_layout_chosen_during_the_profile_is_the_one_of_all_monitors(
    #[values(false, true)] areas: bool,
    #[values(false, true)] tray: bool,
) {
    let mut fx = session(areas, 2);
    let wall = follow_profiles_at(&mut fx, 19);
    let pick = if tray {
        // The session keeps the monitor of the last focus, so the command must clear that too.
        let desk = &fx.shared.inventory;
        desk.lock().unwrap().as_mut().unwrap().active_window = None;
        fx.push_event(tessera_backend::BackendEvent::ActiveWindowChanged(None));
        settle(&mut fx.session);
        fx.handle(Input::Command(Command::SetActiveWindow(None)))
            .unwrap();
        assert_eq!(fx.session.state().command_output(), None);
        let menu = tessera_app::wiring::tray_model(&fx.session);
        assert_eq!(menu.active_layout, Wide, "the layout of A, which it names");
        Input::Tray(tessera_ui::tray::TrayAction::SelectLayout(Column))
    } else {
        on_a(&fx, Command::SelectLayout(Column))
    };
    fx.handle(pick).unwrap();
    assert_eq!(layouts(&fx), [Column, Column]);
    fx.handle(Input::Reload).unwrap();
    assert_eq!(profile(&fx), Some("evening"));
    assert_eq!(layouts(&fx), [Column, Column]);

    wall.set(at(12));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(profile(&fx), None);
    assert_eq!(layouts(&fx), [Column, Column]);
    wall.set(at(19));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(profile(&fx), Some("evening"));
    assert_eq!(layouts(&fx), [Wide, Column]);
    fx.write_scheduled_save();
    fx.session = restart(&fx);
    assert_eq!(layouts(&fx), [Column, Column]);
}

#[rstest]
fn a_layout_chosen_during_the_profile_follows_the_new_number_of_its_monitor(
    #[values(false, true)] areas: bool,
) {
    let mut fx = session(areas, 2);
    follow_profiles_at(&mut fx, 19);
    let a = output_id(&fx.session, "A");
    let pick = on_a(&fx, Command::SelectLayout(Column));
    fx.handle(pick).unwrap();
    fx.write_scheduled_save();

    let mut desk = fx.shared.inventory.lock().unwrap().clone().unwrap();
    let mut alone = desk.clone();
    alone.outputs.remove(0);
    alone.outputs[0].primary = true;
    for window in &mut alone.windows {
        window.output = Some(SCREEN_B);
    }
    plug(&mut fx, alone);
    let new = tessera_backend::OutputId::new(77);
    desk.outputs[0].output = new;
    for window in &mut desk.windows {
        if window.output == Some(SCREEN_A) {
            window.output = Some(new);
        }
    }
    plug(&mut fx, desk);
    assert_ne!(output_id(&fx.session, "A"), a);
    assert_eq!(layouts(&fx), [Column, Column]);
}

#[test]
fn the_size_of_the_main_area_changes_only_what_the_profile_shows() {
    let mut fx = session(false, 2);
    let saved = text(&fx);
    let wall = follow_profiles_at(&mut fx, 19);
    let ratio = |fx: &Fixture, monitor| {
        let state = fx.session.state();
        let entry = state.effective(Some(output_id(&fx.session, monitor)));
        entry.options.main_pane_ratio
    };
    let resize = on_a(&fx, Command::SetMainPaneRatio(0.7));
    fx.handle(resize).unwrap();
    assert_eq!((ratio(&fx, "A"), ratio(&fx, "B")), (0.7, 0.5));
    wall.set(at(12));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(ratio(&fx, "A"), 0.5);
    fx.write_scheduled_save();
    assert_eq!(text(&fx), saved);
}

#[test]
fn the_layout_follows_the_choice_between_one_layout_and_one_for_each_monitor() {
    let mut fx = session(false, 2);
    follow_profiles_at(&mut fx, 19);
    for mode in [
        ArrangementMode::IndependentPerOutput,
        ArrangementMode::Shared,
    ] {
        fx.handle(Input::Command(Command::SelectArrangement(mode)))
            .unwrap();
        assert_eq!(layouts(&fx), [Wide, Tall], "{mode:?}");
    }
}

#[test]
fn a_script_for_all_monitors_waits_beneath_the_layout_of_the_profile() {
    let mut fx = session(false, 2);
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    let script = |fx: &Fixture, monitor| {
        let output = output_id(&fx.session, monitor);
        fx.session.custom_layout_of(Some(output)).is_some()
    };
    let wall = follow_profiles_at(&mut fx, 19);
    assert_eq!((script(&fx, "A"), script(&fx, "B")), (false, true));
    wall.set(at(12));
    fx.handle(Input::Tick).unwrap();
    assert_eq!((script(&fx, "A"), script(&fx, "B")), (true, true));
}

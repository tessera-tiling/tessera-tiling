// SPDX-License-Identifier: GPL-3.0-or-later
//! The arrangement chosen for the outputs is in the file and in force at the next start,
//! whatever input chose it.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use rstest::rstest;
use tessera_app::wiring::App;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_core::{ArrangementMode, Command};
use tessera_ui::PreferencesChange;
use tessera_ui::preferences::ArrangementChoice;

/// Workspace 0 has a layout for each monitor; nothing says yet that they apply.
const TWO_MONITORS: &str = "\
layouts: [column, tall, wide, grid]
tessera-workspace-layouts:
  \"0\":
    layout: grid
    outputs:
      A: { layout: column, main-pane-ratio: 0.305 }
      B: wide
";

const KEY: &str = "independent-layouts-per-output";

fn two_monitors(config: &str) -> Fixture {
    let fx = fixture_with(config, Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx
}

fn frames(fx: &Fixture) -> Vec<Rect> {
    let inventory = fx.shared.inventory.lock().unwrap();
    let windows = &inventory.as_ref().expect("the desk has windows").windows;
    windows.iter().map(|window| window.frame).collect()
}

fn layouts(session: &App) -> [LayoutId; 2] {
    ["A", "B"].map(|name| {
        let output = output_id(session, name);
        session.state().layouts()[&session.state().layout_slot(Some(output))].layout()
    })
}

fn start(session: &mut App) {
    session
        .handle(Input::Start)
        .result
        .expect("the session starts");
    session.handle(Input::Tick).result.expect("the tick runs");
}

#[rstest]
#[case::switch(Input::Preferences(PreferencesChange::SetArrangement(
    ArrangementChoice::IndependentPerOutput
)))]
#[case::action(Input::Action("arrangement-independent-per-output".to_owned()))]
#[case::command(Input::Command(Command::SelectArrangement(
    ArrangementMode::IndependentPerOutput
)))]
fn a_layout_per_output_is_in_force_after_a_restart(#[case] input: Input) {
    let mut fx = two_monitors(TWO_MONITORS);
    start(&mut fx.session);
    let shared = frames(&fx);

    fx.handle(input).expect("the input applies");
    fx.handle(Input::Tick).expect("the tick runs");
    let independent = frames(&fx);
    assert_ne!(independent, shared, "the choice moves the windows");

    let mut restarted = reopen(&fx.config, &fx.shared);
    start(&mut restarted);
    assert_eq!(
        restarted.state().policy.arrangement,
        ArrangementMode::IndependentPerOutput
    );
    assert_eq!(layouts(&restarted), [LayoutId::Column, LayoutId::Wide]);
    assert_eq!(frames(&fx), independent);

    apply_change(
        &mut restarted,
        PreferencesChange::SetArrangement(ArrangementChoice::Shared),
    )
    .expect("the switch turns off");
    drop(restarted);
    let mut again = reopen(&fx.config, &fx.shared);
    start(&mut again);
    assert_eq!(again.state().policy.arrangement, ArrangementMode::Shared);
    assert_eq!(frames(&fx), shared);
}

#[test]
fn a_file_without_the_key_shares_one_layout_and_stays_as_it_is() {
    let fx = two_monitors(TWO_MONITORS);
    assert_eq!(
        fx.session.state().policy.arrangement,
        ArrangementMode::Shared
    );
    assert_eq!(layouts(&fx.session), [LayoutId::Grid; 2]);
    assert_eq!(
        std::fs::read_to_string(&fx.config).expect("the file reads"),
        TWO_MONITORS
    );
}

#[test]
fn an_output_without_a_layout_of_its_own_starts_with_the_one_of_the_workspace() {
    let fx = two_monitors(&format!(
        "{KEY}: true\nlayouts: [column, tall, wide, grid]\ntessera-workspace-layouts:\n  \"0\": grid\n"
    ));
    assert_eq!(layouts(&fx.session), [LayoutId::Grid; 2]);
}

#[test]
fn a_reload_follows_the_key_in_both_directions() {
    let mut fx = two_monitors(TWO_MONITORS);
    for (value, mode, expected) in [
        (
            true,
            ArrangementMode::IndependentPerOutput,
            [LayoutId::Column, LayoutId::Wide],
        ),
        (false, ArrangementMode::Shared, [LayoutId::Grid; 2]),
    ] {
        std::fs::write(&fx.config, format!("{KEY}: {value}\n{TWO_MONITORS}")).unwrap();
        fx.handle(Input::Reload).expect("the file reloads");
        assert_eq!(fx.session.state().policy.arrangement, mode);
        assert_eq!(layouts(&fx.session), expected);
    }
}

#[test]
fn command_changes_survive_restart_together() {
    let mut fx = two_monitors(&TWO_MONITORS.replace("column, main", "tall, main"));
    start(&mut fx.session);
    let values = |app: &App| {
        let state = app.state();
        (
            state.policy.arrangement,
            state.policy.window_max_count,
            state.layouts()[&state.layout_slot(Some(output_id(app, "A")))]
                .options
                .main_pane_ratio,
        )
    };
    let before = values(&fx.session);
    for command in [
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        Command::IncreaseWindowMaxCount,
        Command::ExpandMain,
    ] {
        fx.handle(Input::Command(command)).unwrap();
    }
    let after = values(&fx.session);
    assert_ne!(before.0, after.0);
    assert_ne!(before.1, after.1);
    assert_ne!(before.2, after.2);
    fx.session.save().unwrap();
    let mut restarted = reopen(&fx.config, &fx.shared);
    start(&mut restarted);
    assert_eq!(values(&restarted), after);
}

const REVIEW_PROFILE: &str = "\
per-workspace-layouts: false
layouts: [tall, wide, grid, column]
tessera-output-layouts: { A: column, B: wide }
profiles:
  - name: evening
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      output-layouts: { A: grid }
";

#[rstest]
#[case::per_monitor(true)]
#[case::shared_then_per_monitor(false)]
fn review_a_profile_switch_gives_each_monitor_the_layout_of_the_profile(#[case] independent: bool) {
    use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
    use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
    let at = |hour| {
        Fact::Known(LocalTime {
            day: Weekday::Mon,
            minute: LocalMinute::from_hm(hour, 0).unwrap(),
        })
    };
    let mut fx = two_monitors(&format!("{KEY}: {independent}\n{REVIEW_PROFILE}"));
    let clock = std::sync::Arc::new(FakeWallClock::default());
    clock.set(at(12));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
    fx.session.with_feature_access(pro());
    start(&mut fx.session);
    let arrange = |fx: &mut Fixture, mode| {
        fx.handle(Input::Command(Command::SelectArrangement(mode)))
            .unwrap();
    };
    clock.set(at(19));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.active_profile().is_some());
    if !independent {
        assert_eq!(layouts(&fx.session), [LayoutId::Tall; 2]);
        arrange(&mut fx, ArrangementMode::IndependentPerOutput);
    }
    assert_eq!(layouts(&fx.session), [LayoutId::Grid, LayoutId::Wide]);
    if !independent {
        arrange(&mut fx, ArrangementMode::Shared);
    }
    clock.set(at(23));
    fx.handle(Input::Tick).unwrap();
    assert!(fx.session.active_profile().is_none());
    if !independent {
        arrange(&mut fx, ArrangementMode::IndependentPerOutput);
    }
    assert_eq!(layouts(&fx.session), [LayoutId::Column, LayoutId::Wide]);
}

#[rstest]
#[case::per_monitor(true)]
#[case::shared_then_per_monitor(false)]
fn review_a_monitor_that_returns_has_its_own_layout(#[case] independent: bool) {
    let mut fx = two_monitors(&format!("{KEY}: {independent}\n{TWO_MONITORS}"));
    start(&mut fx.session);
    for connected in [false, true] {
        let mut inventory = snapshot();
        if !connected {
            inventory.outputs.retain(|output| output.output != SCREEN_B);
            for window in &mut inventory.windows {
                window.output = Some(SCREEN_A);
            }
        }
        *fx.shared.inventory.lock().unwrap() = Some(inventory);
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(tessera_backend::BackendEvent::OutputsChanged);
        fx.handle(Input::Tick).unwrap();
    }
    if !independent {
        fx.handle(Input::Command(Command::SelectArrangement(
            ArrangementMode::IndependentPerOutput,
        )))
        .unwrap();
    }
    assert_eq!(layouts(&fx.session), [LayoutId::Column, LayoutId::Wide]);
}

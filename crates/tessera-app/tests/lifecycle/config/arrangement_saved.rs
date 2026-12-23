// SPDX-License-Identifier: GPL-3.0-or-later
//! The arrangement chosen for the outputs is in the file and in force at the next start,
//! whatever input chose it.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use rstest::rstest;
use tessera_app::wiring::App;
use tessera_app_test_support::FakeCustomLayouts;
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

/// The desk without monitor B, whose window is on A.
fn without_b() -> tessera_backend::Snapshot {
    let mut inventory = snapshot();
    inventory.outputs.retain(|output| output.output != SCREEN_B);
    for window in &mut inventory.windows {
        window.output = Some(SCREEN_A);
    }
    inventory
}

pub(super) fn connect_b(fx: &mut Fixture, connected: bool) {
    let inventory = if connected { snapshot() } else { without_b() };
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(tessera_backend::BackendEvent::OutputsChanged);
    fx.handle(Input::Tick).expect("the tick runs");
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
    connect_b(&mut fx, false);
    connect_b(&mut fx, true);
    if !independent {
        fx.handle(Input::Command(Command::SelectArrangement(
            ArrangementMode::IndependentPerOutput,
        )))
        .unwrap();
    }
    assert_eq!(layouts(&fx.session), [LayoutId::Column, LayoutId::Wide]);
}

/// Wide with a main pane of 62 % is saved for monitor B, which is not connected at the start.
fn started_without_b(per_workspace: bool, b: &str) -> Fixture {
    let saved = if per_workspace {
        format!(
            "tessera-workspace-layouts:\n  \"0\": {{ layout: tall, outputs: {{ B: {b} }} }}\n  \"1\": {{ layout: tall, outputs: {{ B: grid }} }}\n"
        )
    } else {
        format!("tessera-output-layouts: {{ A: tall, B: {b} }}\n")
    };
    let mut fx = fixture_with(
        &format!(
            "{KEY}: true\nper-workspace-layouts: {per_workspace}\nlayouts: [tall, wide, grid]\nfloat-small-windows: false\n{saved}"
        ),
        Some(without_b()),
    );
    *fx.shared.apply_frames.lock().unwrap() = true;
    start(&mut fx.session);
    fx
}

/// The layout, main pane and custom layout of B.
fn shown_on_b(session: &App) -> (LayoutId, f64, Option<String>) {
    let entry = session.state().effective(Some(output_id(session, "B")));
    (
        entry.layout(),
        entry.options.main_pane_ratio,
        entry.custom_key().map(str::to_owned),
    )
}

#[rstest]
fn a_monitor_connected_after_the_start_keeps_its_saved_layout(
    #[values(true, false)] per_workspace: bool,
) {
    let mut fx = started_without_b(per_workspace, "{ layout: wide, main-pane-ratio: 0.62 }");
    connect_b(&mut fx, true);
    assert_eq!(shown_on_b(&fx.session), (LayoutId::Wide, 0.62, None));

    // A command on A writes the entries of every connected monitor.
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.55)))
        .expect("the command runs");
    fx.write_scheduled_save();
    let mut restarted = reopen(&fx.config, &fx.shared);
    start(&mut restarted);
    assert_eq!(shown_on_b(&restarted), (LayoutId::Wide, 0.62, None));
    if per_workspace {
        execute_confirmed(
            &mut fx.session,
            &fx.shared,
            Command::SelectWorkspace(tessera_core::WorkspaceId::new(1)),
        );
        assert_eq!(shown_on_b(&fx.session).0, LayoutId::Grid, "the other area");
    }
}

#[rstest]
fn a_monitor_connected_again_keeps_what_the_session_set(
    #[values(true, false)] per_workspace: bool,
) {
    let mut fx = started_without_b(per_workspace, "wide");
    connect_b(&mut fx, true);
    let b = output_id(&fx.session, "B");
    for command in [
        Command::SelectLayout(LayoutId::Grid),
        Command::SetMainPaneRatio(0.7),
    ] {
        fx.handle(Input::Command(Command::OnOutput {
            output: b,
            command: Box::new(command),
        }))
        .expect("the command runs");
    }
    connect_b(&mut fx, false);
    connect_b(&mut fx, true);
    assert_eq!(shown_on_b(&fx.session), (LayoutId::Grid, 0.7, None));
}

#[test]
fn a_monitor_connected_after_the_start_runs_its_saved_custom_layout() {
    let mut fx = started_without_b(true, "{ layout: wide, custom-layout: spiral }");
    fx.session.with_feature_access(pro());
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral", "x",
        )])));
    let clock = fx.manual_clock();
    connect_b(&mut fx, true);
    assert_eq!(
        shown_on_b(&fx.session),
        (LayoutId::Wide, 0.5, Some("spiral".to_owned()))
    );
    // A change of the monitors is laid out once they are stable.
    clock.advance(std::time::Duration::from_secs(2));
    fx.handle(Input::Tick).expect("the tick runs");
    assert_eq!(
        fx.session.pending_custom_layouts(),
        1,
        "the script arranges B"
    );
}

/// The split saved for B waits for its second window, and a command on A does not forget it.
#[rstest]
fn a_monitor_connected_with_too_few_windows_keeps_its_saved_splits(
    #[values(true, false)] per_workspace: bool,
    #[values(true, false)] independent: bool,
) {
    let saved = if per_workspace {
        "tessera-workspace-layouts:\n  \"0\": { layout: bsp, bsp-splits: { B: [300] } }\n"
    } else {
        "active-layout: bsp\ntessera-output-layouts:\n  \"*\": { layout: bsp, bsp-splits: { 0/B: [300] } }\n"
    };
    let mut fx = fixture_with(
        &format!(
            "{KEY}: {independent}\nper-workspace-layouts: {per_workspace}\nlayouts: [tall, bsp]\nfloat-small-windows: false\n{saved}"
        ),
        Some(without_b()),
    );
    *fx.shared.apply_frames.lock().unwrap() = true;
    start(&mut fx.session);
    connect_b(&mut fx, true);
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.55)))
        .expect("the command runs");
    fx.write_scheduled_save();

    // The second window that the saved split divides opens on B.
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_B, rect(1010, 10, 300, 300)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let mut restarted = reopen(&fx.config, &fx.shared);
    start(&mut restarted);
    let b = output_id(&restarted, "B");
    let widths: Vec<_> = restarted
        .state()
        .placements_for_output(b)
        .expect("the layout fits")
        .iter()
        .map(|placement| placement.frame.width())
        .collect();
    assert!(
        widths[0] * 2 < widths[1],
        "the first window has 30 %: {widths:?}"
    );
}

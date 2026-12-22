// SPDX-License-Identifier: GPL-3.0-or-later
//! With one layout for every area, the main pane and the splits of each monitor are there after a
//! restart, as they are with a layout for each area.
#[allow(unused_imports)]
use crate::config::common;
use common::*;

use rstest::rstest;
use tessera_app::wiring::App;
use tessera_core::layout::{LayoutId, Placement};
use tessera_core::{ArrangementMode, Command, WorkspaceId};
use tessera_ui::PreferencesChange;

/// The areas hold sizes and splits of their own; two windows are on A and one on B.
const AREAS: &str = "\
layouts: [column, tall, wide, grid]
float-small-windows: false
tessera-workspace-layouts:
  \"0\":
    layout: column
    main-pane-ratio: 0.35
    outputs:
      A: { layout: column, main-pane-ratio: 0.305 }
      B: { layout: tall, main-pane-ratio: 0.7, main-pane-count: 2 }
    bsp-splits:
      \"A:column\": [300, 700]
";

/// Where each monitor puts its windows, and the main pane it has.
fn arranged(session: &App) -> Vec<(Vec<Placement>, LayoutId, f64, usize)> {
    ["A", "B"]
        .map(|name| {
            let output = output_id(session, name);
            let state = session.state();
            let in_force = state.layouts()[&state.layout_slot(Some(output))].clone();
            (
                state
                    .placements_for_output(output)
                    .expect("the layout fits"),
                in_force.layout(),
                in_force.options.main_pane_ratio,
                in_force.options.main_pane_count,
            )
        })
        .into()
}

fn run(fx: &mut Fixture, command: Command) {
    fx.handle(Input::Command(command))
        .expect("the command runs");
}

fn area_memory(fx: &mut Fixture, on: bool) {
    apply_change(
        &mut fx.session,
        PreferencesChange::SetPerWorkspaceLayouts(on),
    )
    .expect("the option applies");
}

#[rstest]
#[case::one_for_every_monitor(ArrangementMode::Shared)]
#[case::one_per_monitor(ArrangementMode::IndependentPerOutput)]
fn the_sizes_and_splits_of_the_areas_survive_the_option_turned_off(
    #[case] arrangement: ArrangementMode,
) {
    let mut fx = fixture_with(AREAS, Some(snapshot()));
    run(&mut fx, Command::SelectArrangement(arrangement));
    area_memory(&mut fx, false);
    let left = arranged(&fx.session);
    assert_ne!(
        left[0].0[0].frame.width(),
        left[0].0[1].frame.width(),
        "the stored splits are in force"
    );

    fx.write_scheduled_save();
    assert_eq!(arranged(&reopen(&fx.config, &fx.shared)), left);
}

#[rstest]
#[case::one_for_every_monitor(ArrangementMode::Shared)]
#[case::one_per_monitor(ArrangementMode::IndependentPerOutput)]
fn a_main_pane_set_while_the_option_is_off_survives_a_restart_and_a_reload(
    #[case] arrangement: ArrangementMode,
) {
    let mut fx = fixture_with(
        "per-workspace-layouts: false\nlayouts: [tall, wide]\nfloat-small-windows: false\n",
        Some(snapshot()),
    );
    // A refused frame would teach the session a minimum size.
    *fx.shared.apply_frames.lock().unwrap() = true;
    run(&mut fx, Command::SelectArrangement(arrangement));
    run(&mut fx, Command::SetMainPaneRatio(0.7));
    run(&mut fx, Command::SetMainPaneCount(2));
    let left = arranged(&fx.session);
    assert_eq!((left[0].2, left[0].3), (0.7, 2));

    fx.write_scheduled_save();
    assert_eq!(arranged(&reopen(&fx.config, &fx.shared)), left);
    fx.handle(Input::Reload).expect("the file reloads");
    assert_eq!(arranged(&fx.session), left, "after a reload");
}

/// Each memory keeps its own values, whichever is on.
#[test]
fn the_sizes_of_the_areas_stay_while_the_option_is_off() {
    let areas = |fx: &Fixture| {
        let (saved, _) = tessera_config::load_config(&fx.config).expect("the file reads back");
        (
            saved.workspace_layout_entries(),
            saved.workspace_output_layout_entries(0),
            saved.bsp_splits(0),
        )
    };
    let mut fx = fixture_with(
        &format!(
            "per-workspace-layouts: false\n{AREAS}  \"1\": {{ layout: tall, main-pane-ratio: 0.6 }}\n"
        ),
        Some(snapshot()),
    );
    let before = areas(&fx);
    run(&mut fx, Command::SetMainPaneRatio(0.8));
    fx.write_scheduled_save();
    assert_eq!(areas(&fx), before, "turned off, the areas are not written");

    area_memory(&mut fx, true);
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    let shown = fx.session.state().effective(None);
    assert_eq!(
        (shown.layout(), shown.options.main_pane_ratio),
        (LayoutId::Tall, 0.6)
    );
}

/// A file from before the sizes were stored.
#[test]
fn a_file_with_only_the_names_of_the_layouts_starts_on_the_default_main_pane() {
    let mut fx = fixture_with(
        "per-workspace-layouts: false\nlayouts: [tall, wide]\n\
         tessera-output-layouts: { A: column, B: wide }\n",
        Some(snapshot()),
    );
    run(
        &mut fx,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    );
    let shown: Vec<_> = arranged(&fx.session)
        .into_iter()
        .map(|(_, layout, ratio, count)| (layout, ratio, count))
        .collect();
    assert_eq!(
        shown,
        [(LayoutId::Column, 0.5, 1), (LayoutId::Wide, 0.5, 1)]
    );
}

fn review_ratio(session: &App, name: &str) -> f64 {
    let output = output_id(session, name);
    session
        .state()
        .effective(Some(output))
        .options
        .main_pane_ratio
}

fn review_layouts(session: &App) -> [LayoutId; 2] {
    ["A", "B"].map(|name| {
        let output = output_id(session, name);
        session.state().effective(Some(output)).layout()
    })
}

#[rstest]
#[case::per_workspace("true")]
#[case::global("false")]
fn review_a_layout_picked_for_one_monitor_keeps_the_main_pane(#[case] per_workspace: &str) {
    let mut fx = fixture_with(
        &format!(
            "per-workspace-layouts: {per_workspace}\nlayouts: [tall, wide]\nfloat-small-windows: false\n"
        ),
        Some(snapshot()),
    );
    *fx.shared.apply_frames.lock().unwrap() = true;
    run(&mut fx, Command::SetMainPaneRatio(0.7));
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 0,
            output: "B".to_owned(),
            layout: LayoutId::Wide,
        },
    )
    .expect("the pick applies");
    assert_eq!(
        review_layouts(&fx.session),
        [LayoutId::Tall, LayoutId::Wide]
    );
    assert_eq!(
        (
            review_ratio(&fx.session, "A"),
            review_ratio(&fx.session, "B")
        ),
        (0.7, 0.7)
    );
}

#[test]
fn review_equal_splits_stay_equal_when_each_monitor_gets_its_own_layout() {
    let mut fx = fixture_with(AREAS, Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    area_memory(&mut fx, false);
    let widths = |fx: &Fixture| {
        let a = &arranged(&fx.session)[0].0;
        (a[0].frame.width(), a[1].frame.width())
    };
    let before = widths(&fx);
    assert_ne!(before.0, before.1);
    run(&mut fx, Command::EqualizeSplits);
    let equal = widths(&fx);
    assert!(equal.0.abs_diff(equal.1) <= 1, "{equal:?}");
    run(
        &mut fx,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    );
    assert_eq!(widths(&fx), equal);
}

#[test]
fn review_a_reload_that_turns_both_memories_on_keeps_the_layout_on_screen() {
    const FILE: &str = "layouts: [tall, wide, grid, column]\ntessera-workspace-layouts:\n  \"0\":\n    layout: grid\n    outputs: { A: column, B: wide }\n";
    let mut fx = fixture_with(
        &format!("per-workspace-layouts: false\n{FILE}"),
        Some(snapshot()),
    );
    let shown = review_layouts(&fx.session);
    std::fs::write(
        &fx.config,
        format!("per-workspace-layouts: true\nindependent-layouts-per-output: true\n{FILE}"),
    )
    .unwrap();
    fx.handle(Input::Reload).expect("the file reloads");
    assert_eq!(review_layouts(&fx.session), shown);
}

#[test]
fn review_an_explicit_choice_replaces_the_layout_the_file_remembers() {
    let mut fx = fixture_with(
        "per-workspace-layouts: false\nindependent-layouts-per-output: true\nrestore-layouts-on-launch: false\nlayouts: [tall, wide]\ntessera-output-layouts: { A: wide }\n",
        Some(snapshot()),
    );
    assert_eq!(review_layouts(&fx.session)[0], LayoutId::Tall);
    run(&mut fx, Command::SelectLayout(LayoutId::Tall));
    fx.write_scheduled_save();
    let (saved, _) = tessera_config::load_config(&fx.config).expect("the file reads back");
    assert_eq!(saved.output_layouts().get("A"), Some(&LayoutId::Tall));
}

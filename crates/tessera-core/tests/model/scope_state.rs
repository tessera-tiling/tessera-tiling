// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavior tests for tiling scopes, application state and commands.

use crate::model::seams::*;

use crate::model::commands_support::{assert_atomic, assert_no_write, assert_session_error};

use crate::model::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::{
    Command, CoreError, Direction, Effect, MAX_MAIN_RATIO, MIN_MAIN_RATIO,
};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, Placement, WindowId};
use tessera_core::model::{ArrangementMode, OutputId, Session, TilingScope, WorkspaceId};
use tessera_core::observed::{Window, WindowMembership};

const A: OutputId = OutputId::new(0);
const B: OutputId = OutputId::new(1);

const A_AREA: (i32, i32, u32, u32) = (0, 0, 1000, 800);
const B_AREA: (i32, i32, u32, u32) = (1000, 0, 1000, 800);

use crate::model::rects::rect;
use crate::model::windows::window_on;

fn area(spec: (i32, i32, u32, u32)) -> Rect {
    rect(spec.0, spec.1, spec.2, spec.3)
}

fn plain(id: u64, output: OutputId, workspace: WorkspaceId) -> Window {
    let mut w = window_on(id, output, workspace);
    w.observed.frame = Some(rect(0, 0, 800, 600));
    w.observed.identity.instance = "tessera-test".into();
    w.observed.identity.class = "TesseraTest".into();
    w
}

/// Three tiled windows on output `A`, two on output `B`, all on workspace 0.
fn two_output_state() -> Session {
    let mut state = Session::default();
    state.set_work_area(A, area(A_AREA));
    state.set_work_area(B, area(B_AREA));
    state.windows = [
        plain(1, A, WorkspaceId::new(0)),
        plain(2, A, WorkspaceId::new(0)),
        plain(3, A, WorkspaceId::new(0)),
        plain(10, B, WorkspaceId::new(0)),
        plain(11, B, WorkspaceId::new(0)),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    state
}

fn placements_for(result: &[(OutputId, Vec<Placement>)], output: OutputId) -> Vec<Placement> {
    result
        .iter()
        .find(|(id, _)| *id == output)
        .map(|(_, placements)| placements.clone())
        .expect("output is tiled")
}

fn windows_of(placements: &[Placement]) -> Vec<WindowId> {
    placements
        .iter()
        .map(|placement| placement.window)
        .collect()
}

fn applied_outputs(effects: &[Effect]) -> Vec<OutputId> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::ApplyFrames { output, .. } => Some(*output),
            _ => None,
        })
        .collect()
}

fn untouched_outputs(effects: &[Effect]) -> Vec<OutputId> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::LeaveUntouched { output } => Some(*output),
            _ => None,
        })
        .collect()
}

fn assert_inside(area: Rect, placements: &[Placement]) {
    for placement in placements {
        assert_eq!(
            area.intersection(placement.frame),
            Some(placement.frame),
            "frame {:?} escapes work area {:?}",
            placement.frame,
            area
        );
    }
}

// 1. Defaults.
#[test]
fn defaults_are_all_outputs_shared_tall() {
    let state = Session::default();

    assert_eq!(state.policy.scope, TilingScope::AllOutputs);
    assert_eq!(state.policy.arrangement, ArrangementMode::Shared);
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
    assert_eq!(state.effective(None).options, LayoutOptions::default());
    assert_eq!(state.workspace, WorkspaceId::new(0));
    assert_eq!(state.active_window(), None);

    assert_eq!(
        state.configured_layouts(),
        vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column
        ]
    );
}

// 2. The XFCE workspace is global: one switch filters every output.
#[test]
fn workspace_is_global_and_filters_every_output() {
    let mut state = Session::default();
    state.set_work_area(A, area(A_AREA));
    state.set_work_area(B, area(B_AREA));
    state.windows = [
        plain(1, A, WorkspaceId::new(0)),
        plain(2, A, WorkspaceId::new(1)),
        plain(3, B, WorkspaceId::new(0)),
        plain(4, B, WorkspaceId::new(1)),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");

    let effects = apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();

    assert_eq!(state.workspace, WorkspaceId::new(1));
    // The focused window left the selected workspace.
    assert_eq!(state.active_window(), None);
    assert_eq!(
        effects,
        vec![Effect::ActivateWorkspace {
            workspace: WorkspaceId::new(1)
        }]
    );

    let tiled = state.try_tile_outputs().unwrap();
    assert_eq!(
        windows_of(&placements_for(&tiled, A)),
        vec![WindowId::new(2)]
    );
    assert_eq!(
        windows_of(&placements_for(&tiled, B)),
        vec![WindowId::new(4)]
    );

    let every_tiled: Vec<WindowId> = tiled
        .iter()
        .flat_map(|(_, placements)| windows_of(placements))
        .collect();
    assert!(!every_tiled.contains(&WindowId::new(1)));
    assert!(!every_tiled.contains(&WindowId::new(3)));

    // Switching to the same workspace again changes nothing observable.
    assert_no_write(
        &mut state,
        Command::SelectWorkspace(WorkspaceId::new(1)),
        Vec::<Effect>::new(),
    );
}

// 3. Shared arrangement: one layout, geometry computed per output.
#[test]
fn shared_arrangement_tiles_each_output_inside_its_own_work_area() {
    let mut state = two_output_state();

    let tiled = state.try_tile_outputs().unwrap();
    assert_eq!(
        tiled.iter().map(|(output, _)| *output).collect::<Vec<_>>(),
        vec![A, B]
    );

    let a = placements_for(&tiled, A);
    let b = placements_for(&tiled, B);
    assert_inside(area(A_AREA), &a);
    assert_inside(area(B_AREA), &b);
    assert_eq!(
        windows_of(&a),
        vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)]
    );
    assert_eq!(windows_of(&b), vec![WindowId::new(10), WindowId::new(11)]);
    // No window is tiled on both outputs and none crosses the boundary.
    assert!(
        a.iter()
            .all(|left| !b.iter().any(|right| right.window == left.window))
    );

    // The one shared layout applies to every output.
    apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    let tiled = state.try_tile_outputs().unwrap();
    assert_eq!(placements_for(&tiled, A)[0].frame, rect(0, 0, 1000, 400));
    assert_eq!(placements_for(&tiled, B)[0].frame, rect(1000, 0, 1000, 400));
}

// 4. One-output scope isolation.
#[test]
fn output_scope_leaves_other_outputs_untouched() {
    let mut state = two_output_state();
    let b_before = state.placements_for_output(B).unwrap();

    let effects = apply_command(&mut state, Command::SelectScope(TilingScope::Output(A))).unwrap();

    assert_eq!(state.policy.scope, TilingScope::Output(A));
    assert_eq!(applied_outputs(&effects), vec![A]);
    assert_eq!(untouched_outputs(&effects), vec![B]);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::ApplyFrames { output, .. } if *output == B))
    );

    let tiled = state.try_tile_outputs().unwrap();
    assert_eq!(tiled.len(), 1);
    assert_eq!(windows_of(&placements_for(&tiled, A)).len(), 3);
    // `B` is left alone, not reported as an error, and keeps its frames.
    assert_eq!(state.placements_for_output(B).unwrap(), b_before);

    assert_atomic(
        &mut state,
        Command::SelectScope(TilingScope::Output(OutputId::new(9))),
        CoreError::UnknownOutput(OutputId::new(9)),
    );
}

// 5. Independent mode keeps per-output layouts apart.
#[test]
fn independent_arrangement_keeps_per_output_layouts_separate() {
    let mut state = two_output_state();
    apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();

    // Seeding copies the shared layout, so nothing moves yet.
    assert_eq!(state.effective(Some(A)), state.effective(Some(B)));
    let b_before = state.placements_for_output(B).unwrap();

    let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Maximized)).unwrap();

    assert_eq!(
        state.layouts()[&state.layout_slot(Some(A))].layout(),
        LayoutId::Maximized
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(B))].layout(),
        LayoutId::Tall
    );
    assert_eq!(state.placements_for_output(B).unwrap(), b_before);
    assert_eq!(applied_outputs(&effects), vec![A]);

    let a = state.placements_for_output(A).unwrap();
    assert!(a.iter().all(|placement| placement.frame == area(A_AREA)));
}

#[test]
fn independent_layout_selection_does_not_write_outside_scope() {
    let mut state = two_output_state();
    apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();
    apply_command(&mut state, Command::SelectScope(TilingScope::Output(A))).unwrap();
    state.record_focus(Some(WindowId::new(10))).unwrap(); // Focus is on out-of-scope B.
    let b_before = state.effective(Some(B));
    let windows_before = state.windows.clone();

    let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    assert_eq!(effects, vec![Effect::LeaveUntouched { output: B }]);
    assert_eq!(state.effective(Some(B)), b_before);
    assert_eq!(state.windows, windows_before);

    let effects = apply_command(&mut state, Command::ExpandMain).unwrap();
    assert_eq!(effects, vec![Effect::LeaveUntouched { output: B }]);
    assert_eq!(state.effective(Some(B)), b_before);

    apply_command(&mut state, Command::SelectScope(TilingScope::AllOutputs)).unwrap();
    assert_eq!(state.effective(Some(B)), b_before);
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(B))].layout(),
        LayoutId::Tall
    );
}

#[test]
fn swap_focused_leaves_out_of_scope_window_order_untouched() {
    let mut state = two_output_state();
    apply_command(&mut state, Command::SelectScope(TilingScope::Output(A))).unwrap();
    state
        .record_focus(Some(WindowId::new(10)))
        .expect("focus a known window");
    let b_windows_before = state
        .windows
        .values()
        .filter(|window| window.output() == B)
        .cloned()
        .collect::<Vec<_>>();
    let all_windows_before = state.windows.clone();

    let effects = apply_command(
        &mut state,
        Command::SwapFocused {
            direction: Direction::Right,
        },
    )
    .unwrap();

    assert_eq!(effects, vec![Effect::LeaveUntouched { output: B }]);
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::ApplyFrames { output, .. } if *output == B))
    );
    assert_eq!(state.windows, all_windows_before);
    assert_eq!(
        state
            .windows
            .values()
            .filter(|window| window.output() == B)
            .cloned()
            .collect::<Vec<_>>(),
        b_windows_before
    );
}

#[test]
fn toggle_sticky_on_an_excluded_output_is_left_untouched() {
    let mut state = two_output_state();
    apply_command(&mut state, Command::SelectScope(TilingScope::Output(A))).unwrap();
    state
        .record_focus(Some(WindowId::new(10)))
        .expect("focus a known window"); // Focus is on out-of-scope B.

    assert_no_write(
        &mut state,
        Command::ToggleSticky,
        vec![Effect::LeaveUntouched { output: B }],
    );
}

#[test]
fn focus_and_swap_handle_empty_and_degenerate_placements() {
    let mut state = two_output_state();
    state
        .windows
        .values_mut()
        .for_each(|window| window.model.set_user_float(true));
    assert_eq!(
        apply_command(&mut state, Command::FocusMain).unwrap_err(),
        CoreError::NoTiledWindows
    );
    assert_eq!(
        apply_command(
            &mut state,
            Command::SwapFocused {
                direction: Direction::Right,
            },
        )
        .unwrap_err(),
        CoreError::NoWindowInDirection(Direction::Right)
    );

    state
        .windows
        .values_mut()
        .for_each(|window| window.model.set_user_float(false));
    state.set_output_layout(A, LayoutId::Maximized);
    assert_eq!(
        apply_command(
            &mut state,
            Command::SwapFocused {
                direction: Direction::Right,
            },
        )
        .unwrap_err(),
        CoreError::NoWindowInDirection(Direction::Right)
    );

    state.windows.retain(|id, _| *id == WindowId::new(1));
    assert_eq!(
        apply_command(
            &mut state,
            Command::SwapFocused {
                direction: Direction::Right,
            },
        )
        .unwrap_err(),
        CoreError::NoWindowInDirection(Direction::Right)
    );
}

#[test]
fn output_without_eligible_windows_has_empty_placements_and_frames_effect() {
    let mut state = two_output_state();
    for window in state.windows.values_mut() {
        if window.output() == B {
            window.observed.membership = WindowMembership::One(WorkspaceId::new(1));
        }
    }

    let tiled = state.try_tile_outputs().unwrap();
    assert_eq!(placements_for(&tiled, B), Vec::<Placement>::new());
    let effects = apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    assert!(effects.contains(&Effect::ApplyFrames {
        output: B,
        placements: Vec::new(),
    }));
}

// 6. Moving a window between outputs retiles both.
#[test]
fn moving_a_window_retiles_both_outputs() {
    let mut state = two_output_state();

    let effects = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(2),
            output: B,
        },
    )
    .unwrap();

    assert_eq!(state.window(WindowId::new(2)).unwrap().output(), B);
    assert_eq!(applied_outputs(&effects), vec![A, B]);

    let tiled = state.try_tile_outputs().unwrap();
    assert_eq!(
        windows_of(&placements_for(&tiled, A)),
        vec![WindowId::new(1), WindowId::new(3)]
    );
    assert_eq!(
        windows_of(&placements_for(&tiled, B)),
        vec![WindowId::new(10), WindowId::new(11), WindowId::new(2)]
    );
    assert_inside(area(B_AREA), &placements_for(&tiled, B));

    // Moving a window onto the output it already occupies is accepted.
    assert_no_write(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(2),
            output: B,
        },
        Vec::<Effect>::new(),
    );
}

// 7. Layout cycling follows the configured list and wraps.
#[test]
fn cycle_layout_uses_the_configured_list_and_wraps() {
    let mut state = two_output_state();
    state
        .set_configured_layouts(vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column])
        .unwrap();

    let effects = apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    assert!(effects.contains(&Effect::ShowLayoutHud));

    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Column);

    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);

    apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Column);

    // A layout outside the configured list restarts at either end.
    apply_command(&mut state, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    apply_command(&mut state, Command::CycleLayout { forward: true }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);

    apply_command(&mut state, Command::SelectLayout(LayoutId::Bsp)).unwrap();
    apply_command(&mut state, Command::CycleLayout { forward: false }).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Column);

    // An empty configured list is rejected by construction.
    assert_session_error(
        &mut state,
        |session| session.set_configured_layouts(Vec::new()),
        CoreError::EmptyConfiguredLayouts,
    );
}

// 8. A failing command leaves the state untouched.
#[test]
fn failing_commands_leave_the_state_unchanged() {
    let mut state = two_output_state();

    state.record_focus(None).expect("focus a known window");
    assert_atomic(&mut state, Command::ToggleFloat, CoreError::NoActiveWindow);

    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    assert_atomic(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(99),
            output: B,
        },
        CoreError::UnknownWindow(WindowId::new(99)),
    );
    assert_atomic(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(1),
            output: OutputId::new(7),
        },
        CoreError::UnknownOutput(OutputId::new(7)),
    );
    // Window 1 is the leftmost frame, so there is nothing to swap with.
    assert_atomic(
        &mut state,
        Command::SwapFocused {
            direction: Direction::Left,
        },
        CoreError::NoWindowInDirection(Direction::Left),
    );
    assert_atomic(
        &mut state,
        Command::DecreaseMainPaneCount,
        CoreError::InvalidMainPaneCount,
    );
}

// 9. Ratio and count commands reach the next tiling result, with clamping.
#[test]
fn ratio_and_count_commands_reach_the_next_tiling_result() {
    fn main_width(state: &Session) -> u32 {
        state.placements_for_output(A).unwrap()[0].frame.width()
    }

    let mut state = two_output_state();
    assert_eq!(main_width(&state), 500);

    apply_command(&mut state, Command::ExpandMain).unwrap();
    assert!((state.effective(None).options.main_pane_ratio - 0.55).abs() < 1e-9);
    assert_eq!(main_width(&state), 550);

    for _ in 0..30 {
        apply_command(&mut state, Command::ExpandMain).unwrap();
    }
    assert!((state.effective(None).options.main_pane_ratio - MAX_MAIN_RATIO).abs() < 1e-9);
    assert_eq!(main_width(&state), 950);

    for _ in 0..40 {
        apply_command(&mut state, Command::ShrinkMain).unwrap();
    }
    assert!((state.effective(None).options.main_pane_ratio - MIN_MAIN_RATIO).abs() < 1e-9);
    assert_eq!(main_width(&state), 50);

    let mut state = two_output_state();
    apply_command(&mut state, Command::IncreaseMainPaneCount).unwrap();
    assert_eq!(state.effective(None).options.main_pane_count, 2);

    let placements = state.placements_for_output(A).unwrap();
    assert_eq!(placements[0].frame, rect(0, 0, 500, 400));
    assert_eq!(placements[1].frame, rect(0, 400, 500, 400));
    assert_eq!(placements[2].frame, rect(500, 0, 500, 800));

    apply_command(&mut state, Command::DecreaseMainPaneCount).unwrap();
    assert_eq!(state.effective(None).options.main_pane_count, 1);
    let placements = state.placements_for_output(A).unwrap();
    assert_eq!(placements[0].frame, rect(0, 0, 500, 800));
}

#[test]
fn a_swap_with_a_window_outside_the_scope_changes_nothing() {
    let mut state = two_output_state();
    apply_command(&mut state, Command::SelectScope(TilingScope::Output(A))).unwrap();
    for (left, right) in [(2, 10), (10, 2)] {
        let [left, right] = [left, right].map(WindowId::new);
        let swap = Command::SwapWindows { left, right };
        assert_no_write(&mut state, swap, vec![Effect::LeaveUntouched { output: B }]);
    }
}

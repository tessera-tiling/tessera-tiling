// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration and unit tests for multi-screen and workspace operations.

use crate::native_commands::seams::*;

use crate::native_commands::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::{Command, CoreError, Effect, ScreenTarget};
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

const OUTPUT_A: OutputId = OutputId::new(0);
const OUTPUT_B: OutputId = OutputId::new(1);

const A_AREA: (i32, i32, u32, u32) = (0, 0, 1000, 800);
const B_AREA: (i32, i32, u32, u32) = (1000, 0, 1000, 800);

use crate::native_commands::rects::rect;

fn sample_window(id: u64, output: OutputId, workspace: WorkspaceId) -> Window {
    let mut w = Window::new(WindowId::new(id), output, workspace);
    w.observed.frame = Some(rect(0, 0, 400, 300));
    w.observed.identity.instance = "test-app".into();
    w.observed.identity.class = "TestApp".into();
    w.observed.client = tessera_core::geometry::Rect::new(0, 0, 400, 300);
    w
}

fn setup_two_outputs_state() -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT_A, rect(A_AREA.0, A_AREA.1, A_AREA.2, A_AREA.3));
    state.set_work_area(OUTPUT_B, rect(B_AREA.0, B_AREA.1, B_AREA.2, B_AREA.3));
    state.windows = [
        sample_window(1, OUTPUT_A, WorkspaceId::new(0)),
        sample_window(2, OUTPUT_A, WorkspaceId::new(0)),
        sample_window(3, OUTPUT_B, WorkspaceId::new(0)),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    state
}

#[test]
fn moving_windows_across_outputs_updates_both_placements_cleanly() {
    let mut state = setup_two_outputs_state();

    let initial_a = state.placements_for_output(OUTPUT_A).unwrap();
    let initial_b = state.placements_for_output(OUTPUT_B).unwrap();
    assert_eq!(initial_a.len(), 2);
    assert_eq!(initial_b.len(), 1);
    assert_eq!(initial_a[0].window, WindowId::new(1));
    assert_eq!(initial_a[1].window, WindowId::new(2));
    assert_eq!(initial_b[0].window, WindowId::new(3));

    // Move window 2 from output A to output B.
    state
        .move_window_to_output(
            WindowId::new(2),
            OUTPUT_B,
            tessera_core::observed::MoveOrigin::User,
        )
        .expect("move window to output");

    let updated_a = state.placements_for_output(OUTPUT_A).unwrap();
    let updated_b = state.placements_for_output(OUTPUT_B).unwrap();

    // Output A now has only window 1, which expands to the full work area.
    assert_eq!(updated_a.len(), 1);
    assert_eq!(updated_a[0].window, WindowId::new(1));
    assert_eq!(
        updated_a[0].frame,
        rect(A_AREA.0, A_AREA.1, A_AREA.2, A_AREA.3)
    );

    // Output B now has both window 3 (main) and window 2 (secondary).
    assert_eq!(updated_b.len(), 2);
    assert_eq!(updated_b[0].window, WindowId::new(3));
    assert_eq!(updated_b[1].window, WindowId::new(2));

    // Verify all placements on B stay strictly inside B's work area without overlap.
    let area_b = rect(B_AREA.0, B_AREA.1, B_AREA.2, B_AREA.3);
    for placement in &updated_b {
        assert_eq!(area_b.intersection(placement.frame), Some(placement.frame));
    }
    assert!(
        updated_b[0]
            .frame
            .intersection(updated_b[1].frame)
            .is_none()
    );

    // Also verify via try_tile_outputs.
    let all_placements = state.try_tile_outputs().unwrap();
    assert_eq!(all_placements.len(), 2);
}

#[test]
fn moving_window_across_outputs_via_command_emits_both_frames() {
    let mut state = setup_two_outputs_state();

    let effects = apply_command(
        &mut state,
        Command::MoveWindowToOutput {
            window: WindowId::new(2),
            output: OUTPUT_B,
        },
    )
    .expect("command success");

    let mut applied_outputs = Vec::new();
    for effect in effects {
        if let Effect::ApplyFrames { output, placements } = effect {
            applied_outputs.push(output);
            if output == OUTPUT_A {
                assert_eq!(placements.len(), 1);
                assert_eq!(placements[0].window, WindowId::new(1));
            } else if output == OUTPUT_B {
                assert_eq!(placements.len(), 2);
                assert_eq!(placements[0].window, WindowId::new(3));
                assert_eq!(placements[1].window, WindowId::new(2));
            }
        }
    }

    assert!(applied_outputs.contains(&OUTPUT_A));
    assert!(applied_outputs.contains(&OUTPUT_B));
}

/// The transfer is the only effect that moves a floating window, and with
/// tiling off no frame effect exists at all, so the command carries it
/// itself: once, ahead of the frames.
#[test]
fn move_window_command_carries_its_own_transfer_effect() {
    let command = Command::MoveWindowToOutput {
        window: WindowId::new(2),
        output: OUTPUT_B,
    };
    let transfer = |effects: &[Effect]| Effect::MoveWindowToOutput {
        window: WindowId::new(2),
        output: OUTPUT_B,
        operation: super::commands_support::move_operation(effects, WindowId::new(2)),
    };
    let count = |effects: &[Effect]| {
        effects
            .iter()
            .filter(|effect| **effect == transfer(effects))
            .count()
    };

    let mut tiled = setup_two_outputs_state();
    let effects = apply_command(&mut tiled, command.clone()).unwrap();
    assert_eq!(effects[0], transfer(&effects), "{effects:?}");
    assert_eq!(count(&effects), 1, "{effects:?}");

    let mut floating = setup_two_outputs_state();
    floating
        .window_mut(WindowId::new(2))
        .unwrap()
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    let effects = apply_command(&mut floating, command.clone()).unwrap();
    assert_eq!(effects[0], transfer(&effects), "{effects:?}");
    assert_eq!(count(&effects), 1, "{effects:?}");

    let mut untiled = setup_two_outputs_state();
    untiled.update_policy(|policy| policy.tiling_enabled = false);
    let effects = apply_command(&mut untiled, command).unwrap();
    assert_eq!(count(&effects), 1, "{effects:?}");
    assert_eq!(untiled.window(WindowId::new(2)).unwrap().output(), OUTPUT_B);
}

#[test]
fn changing_window_workspace_removes_it_from_current_workspace_tiling() {
    let mut state = setup_two_outputs_state();

    // Initially output A has two windows tiled on workspace 0.
    let initial_a = state.placements_for_output(OUTPUT_A).unwrap();
    assert_eq!(initial_a.len(), 2);

    // Move window 2 to workspace 1.
    state
        .move_window_to_workspace(
            WindowId::new(2),
            WorkspaceId::new(1),
            tessera_core::observed::MoveOrigin::User,
        )
        .expect("move window to workspace");

    // Output A on workspace 0 now only tiles window 1.
    let updated_a = state.placements_for_output(OUTPUT_A).unwrap();
    assert_eq!(updated_a.len(), 1);
    assert_eq!(updated_a[0].window, WindowId::new(1));
    assert_eq!(
        updated_a[0].frame,
        rect(A_AREA.0, A_AREA.1, A_AREA.2, A_AREA.3)
    );

    // Window 2 effective membership shows workspace 1.
    let snap2 = state.window(WindowId::new(2)).unwrap();
    assert_eq!(
        state.effective_membership(snap2),
        tessera_core::observed::WindowMembership::One(WorkspaceId::new(1))
    );

    // When workspace 1 is selected, output A tiles window 2.
    state.workspace = WorkspaceId::new(1);
    let ws1_a = state.placements_for_output(OUTPUT_A).unwrap();
    assert_eq!(ws1_a.len(), 1);
    assert_eq!(ws1_a[0].window, WindowId::new(2));

    // And output B on workspace 1 has no eligible windows.
    let ws1_b = state.placements_for_output(OUTPUT_B).unwrap();
    assert!(ws1_b.is_empty());
}

#[test]
fn focus_screen_selects_output_and_updates_active_window() {
    let mut state = setup_two_outputs_state();
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
    let focus = |state: &mut Session, index| {
        apply_command(state, Command::FocusScreen(ScreenTarget::Index(index)))
            .expect("focus screen")
    };

    // Focus screen 1 (OUTPUT_B).
    focus(&mut state, 1);
    assert_eq!(state.focused_output(), Some(OUTPUT_B));
    assert_eq!(state.active_window(), Some(WindowId::new(3)));

    // Focusing screen 1 again retains window 3.
    assert_eq!(focus(&mut state, 1), Vec::<Effect>::new());
    assert_eq!(state.active_window(), Some(WindowId::new(3)));

    // Focus screen 0 (OUTPUT_A).
    focus(&mut state, 0);
    assert_eq!(state.focused_output(), Some(OUTPUT_A));
    assert_eq!(state.active_window(), Some(WindowId::new(1)));

    // Explicitly set active window to window 2 (on OUTPUT_A).
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");
    assert_eq!(focus(&mut state, 0), Vec::<Effect>::new());
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn focus_screen_with_empty_output_sets_active_window_none() {
    let mut state = setup_two_outputs_state();
    // Move window 3 away from output B.
    state
        .move_window_to_output(
            WindowId::new(3),
            OUTPUT_A,
            tessera_core::observed::MoveOrigin::User,
        )
        .unwrap();

    let effects = apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(1)))
        .expect("focus empty screen");
    assert_eq!(effects, vec![Effect::FocusOutput { output: OUTPUT_B }]);
    assert_eq!(state.focused_output(), Some(OUTPUT_B));
    assert_eq!(state.active_window(), None);
}

#[test]
fn invalid_screen_and_window_operations_return_core_errors() {
    let mut state = setup_two_outputs_state();

    let unknown_screen = apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(99)));
    assert_eq!(unknown_screen, Err(CoreError::InvalidScreenIndex(99)));
    let unknown_output = apply_command(
        &mut state,
        Command::FocusScreen(ScreenTarget::Output(OutputId::new(99))),
    );
    assert_eq!(
        unknown_output,
        Err(CoreError::UnknownOutput(OutputId::new(99)))
    );

    let unknown_win_ws = state.move_window_to_workspace(
        WindowId::new(999),
        WorkspaceId::new(1),
        tessera_core::observed::MoveOrigin::User,
    );
    assert_eq!(
        unknown_win_ws,
        Err(CoreError::UnknownWindow(WindowId::new(999)))
    );

    let unknown_win_out = state.move_window_to_output(
        WindowId::new(999),
        OUTPUT_B,
        tessera_core::observed::MoveOrigin::User,
    );
    assert_eq!(
        unknown_win_out,
        Err(CoreError::UnknownWindow(WindowId::new(999)))
    );

    let unknown_out = state.move_window_to_output(
        WindowId::new(1),
        OutputId::new(99),
        tessera_core::observed::MoveOrigin::User,
    );
    assert_eq!(
        unknown_out,
        Err(CoreError::UnknownOutput(OutputId::new(99)))
    );
}

/// A swap naming a window the state does not know is an error, never a reflow
/// reported as done (every other window-id command answers `UnknownWindow`).
#[test]
fn swap_windows_with_an_unknown_id_is_an_error() {
    let mut state = setup_two_outputs_state();
    let before = state.clone();
    for (left, right, unknown) in [(1, 999, 999), (999, 1, 999), (998, 999, 998)] {
        let result = apply_command(
            &mut state,
            Command::SwapWindows {
                left: WindowId::new(left),
                right: WindowId::new(right),
            },
        );
        assert_eq!(
            result,
            Err(CoreError::UnknownWindow(WindowId::new(unknown)))
        );
        assert_eq!(state, before);
    }

    // Control: known windows still trade places.
    apply_command(
        &mut state,
        Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2),
        },
    )
    .unwrap();
    assert_eq!(
        state.area_members(state.workspace, OUTPUT_A)[0],
        WindowId::new(2)
    );
}

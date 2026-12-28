// SPDX-License-Identifier: GPL-3.0-or-later
use crate::model::commands_support::apply_and_confirm as apply_command;
use tessera_core::actions::CustomCommand;
use tessera_core::commands::THROWN_WINDOW_RETURN_DELAY;
use tessera_core::commands::{Command, Direction, Effect};
use tessera_core::commands::{CoreError, ScreenTarget, WorkspaceTarget};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::layout::{LayoutError, LayoutId};
use tessera_core::model::{LayoutChoice, OutputId, Session, WorkspaceId};

use crate::model::commands_support::{assert_atomic, assert_no_write};
use crate::model::windows::window_on;

fn state() -> Session {
    let mut state = Session::default();
    for output in 0..2 {
        state.set_work_area(
            OutputId::new(output),
            Rect::new(output as i32 * 1000, 0, 1000, 800).unwrap(),
        );
    }
    state.windows = (1..=4)
        .map(|id| {
            let w = window_on(id, OutputId::new(u32::from(id > 2)), WorkspaceId::new(0));
            (w.id(), w)
        })
        .collect();
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");
    state
}

#[test]
fn focus_main_returns_to_secondary() {
    let mut state = state();
    apply_command(&mut state, Command::FocusMain).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn circular_focus_without_focus_starts_at_first_window() {
    let mut state = state();
    state.record_focus(None).expect("focus a known window");
    apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
}

#[test]
fn tiling_pause_and_window_limit_are_enforced_by_placement_policy() {
    let mut state = state();
    state.update_policy(|policy| policy.window_max_count = 1);
    assert_eq!(
        state.placements_for_output(OutputId::new(0)).unwrap().len(),
        1
    );
    apply_command(&mut state, Command::DisableTiling).unwrap();
    assert!(
        state
            .placements_for_output(OutputId::new(0))
            .unwrap()
            .is_empty()
    );
    assert!(
        apply_command(&mut state, Command::ExpandMain)
            .unwrap()
            .iter()
            .all(|effect| !matches!(effect, Effect::ApplyFrames { .. }))
    );
}

#[test]
fn new_windows_to_main_is_consumed_by_add_window() {
    let mut state = state();
    state.update_policy(|policy| policy.new_windows_to_main = true);
    let mut window = state.window(WindowId::new(1)).unwrap().clone();
    window.observed.id = WindowId::new(5);
    apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(5))
    );
}

#[test]
fn screen_focus_restores_history_and_empty_outputs_remain_navigable() {
    let mut state = state();
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(4)))).unwrap();
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Previous)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(4)));
    apply_command(&mut state, Command::RemoveWindow(WindowId::new(3))).unwrap();
    apply_command(&mut state, Command::RemoveWindow(WindowId::new(4))).unwrap();
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Previous)).unwrap();
    assert_eq!(
        apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap(),
        vec![Effect::FocusOutput {
            output: OutputId::new(1)
        }]
    );
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn screen_order_and_index_are_unambiguous() {
    let mut state = state();
    state.outputs.reverse();
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(0))).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(3)));
    assert_atomic(
        &mut state,
        Command::FocusScreen(ScreenTarget::Index(2)),
        CoreError::InvalidScreenIndex(2),
    );
}

#[test]
fn throw_screen_has_platform_effect_and_both_reflows_even_for_floating() {
    let mut state = state();
    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .model
        .set_user_float(true);
    let effects = apply_command(&mut state, Command::ThrowScreen(ScreenTarget::Next)).unwrap();
    assert_eq!(
        effects[0],
        Effect::MoveWindowToOutput {
            window: WindowId::new(2),
            output: OutputId::new(1)
        }
    );
    assert_eq!(
        effects
            .iter()
            .filter(|effect| matches!(effect, Effect::MoveWindowToOutput { .. }))
            .count(),
        1,
        "the throw must not emit the transfer twice"
    );
    assert_eq!(
        effects
            .iter()
            .filter(|effect| matches!(effect, Effect::ApplyFrames { .. }))
            .count(),
        2
    );
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(1))
            .last()
            .copied(),
        Some(WindowId::new(2))
    );
    assert_eq!(
        state.window(WindowId::new(2)).unwrap().output(),
        OutputId::new(1)
    );
}

/// The output that refuses its windows is left to the session, which applies the overflow
/// policy to it; the other output gets its frames from the same command.
#[test]
fn a_throw_to_an_output_that_refuses_its_windows_still_places_the_source() {
    let mut state = state();
    state.set_work_area(OutputId::new(1), Rect::new(1000, 0, 1, 1).unwrap());
    let effects = apply_command(&mut state, Command::ThrowScreen(ScreenTarget::Next)).unwrap();
    let source = OutputId::new(0);
    assert!(
        matches!(&effects[1], Effect::ApplyFrames { output, .. } if *output == source),
        "{effects:?}"
    );
    let output = OutputId::new(1);
    assert_eq!(effects.last(), Some(&Effect::Retile { output }));
    assert!(!state.tiled_window_ids(output).is_empty());
}

/// A desk whose second output is too small for any window.
fn state_with_an_output_that_refuses() -> (Session, OutputId) {
    let mut state = state();
    let refuses = OutputId::new(1);
    state.set_work_area(refuses, Rect::new(1000, 0, 1, 1).unwrap());
    (state, refuses)
}

fn size_commands() -> Vec<Command> {
    vec![
        Command::ExpandMain,
        Command::SetMainPaneRatio(0.7),
        Command::IncreaseMainPaneCount,
        Command::SetMainPaneCount(2),
    ]
}

fn layout_commands() -> Vec<Command> {
    vec![
        Command::SelectLayout(LayoutId::Column),
        Command::ToggleLayout(LayoutId::Column),
    ]
}

#[test]
fn a_layout_command_is_refused_where_its_own_output_refuses_the_windows() {
    let (mut state, _) = state_with_an_output_that_refuses();
    state
        .record_focus(Some(WindowId::new(3)))
        .expect("focus a known window");
    for command in layout_commands() {
        assert_atomic(
            &mut state,
            command,
            CoreError::Layout(LayoutError::DegenerateGeometry),
        );
    }
}

/// The step that is not enough alone counts, and the overflow policy, which a retile would
/// call, takes no window out of the output for it.
#[test]
fn a_size_command_goes_through_where_its_own_output_already_refused_the_windows() {
    let focused_there = || {
        let (mut state, own) = state_with_an_output_that_refuses();
        state
            .record_focus(Some(WindowId::new(3)))
            .expect("focus a known window");
        (state, own)
    };
    for command in size_commands() {
        let (mut state, own) = focused_there();
        let before = state.effective(None);
        let effects = apply_command(&mut state, command.clone()).unwrap();
        assert_ne!(state.effective(None), before, "{command:?}");
        assert!(!effects.contains(&Effect::Retile { output: own }));
        let framed = |effect: &Effect| matches!(effect, Effect::ApplyFrames { .. });
        assert!(effects.iter().any(framed), "the other output: {effects:?}");
    }

    let (mut state, own) = state_with_an_output_that_refuses();
    let named = Command::OnOutput {
        output: own,
        command: Box::new(Command::SetMainPaneRatio(0.7)),
    };
    let effects = apply_command(&mut state, named).unwrap();
    assert!(!effects.contains(&Effect::Retile { output: own }));

    let (mut state, own) = focused_there();
    apply_command(&mut state, Command::ExpandMain).unwrap();
    let effects = apply_command(&mut state, Command::EqualizeSplits).unwrap();
    assert!(!effects.contains(&Effect::Retile { output: own }));
    let default = tessera_core::layout::LayoutOptions::default().main_pane_ratio;
    assert_eq!(state.effective(None).options.main_pane_ratio, default);
}

/// The new order counts at once, and no retile lets the overflow policy take a window out.
#[test]
fn a_swap_goes_through_where_its_own_output_already_refused_the_windows() {
    let (left, right) = (WindowId::new(3), WindowId::new(4));
    for command in [
        Command::SwapMain,
        Command::Swap(Direction::Clockwise),
        Command::SwapWindows { left, right },
    ] {
        let (mut state, own) = state_with_an_output_that_refuses();
        state
            .record_focus(Some(right))
            .expect("focus a known window");
        assert_eq!(state.tiled_window_ids(own), [left, right], "the setup");
        let effects = apply_command(&mut state, command.clone()).unwrap();
        assert_eq!(state.tiled_window_ids(own), [right, left], "{command:?}");
        assert!(!effects.contains(&Effect::Retile { output: own }));
    }
}

#[test]
fn a_size_or_layout_command_goes_through_where_another_output_refuses_the_windows() {
    let cycle = Command::CycleLayout { forward: true };
    let layouts = layout_commands().into_iter().chain([cycle]);
    for command in size_commands().into_iter().chain(layouts) {
        let (mut state, output) = state_with_an_output_that_refuses();
        let before = state.effective(None);
        let effects = apply_command(&mut state, command.clone()).unwrap();
        assert!(
            effects.contains(&Effect::KeepCrowded { output }),
            "{command:?}"
        );
        assert!(!effects.contains(&Effect::Retile { output }), "{command:?}");
        assert_ne!(state.effective(None), before, "{command:?}");
    }
}

#[test]
fn a_shared_column_pick_uses_derived_fit_for_each_output() {
    let (a, b) = (OutputId::new(0), OutputId::new(1));
    for (width, minimum, already_full, accepted) in [
        (300, 310, true, true),
        (1280, 310, false, true),
        (1280, 350, false, false),
    ] {
        let mut state = state();
        state.set_work_area(a, Rect::new(0, 0, 1280, 800).unwrap());
        state.set_work_area(b, Rect::new(1280, 0, width, 800).unwrap());
        for (id, output) in [(5, a), (6, b), (7, b)] {
            let window = window_on(id, output, WorkspaceId::new(0));
            state.windows.insert(window.id(), window);
        }
        state.update_policy(|policy| policy.window_minimum_size.width = minimum);
        assert_eq!(tessera_core::floors_fit(&state, b), !already_full);
        let pick = Command::OnOutput {
            output: a,
            command: Box::new(Command::SelectLayout(LayoutId::Column)),
        };
        let before = state.effective(Some(a)).layout();
        let result = apply_command(&mut state, pick);
        if !accepted {
            assert!(result.is_err());
            assert_eq!(state.effective(Some(a)).layout(), before);
            assert_eq!(state.effective(Some(b)).layout(), before);
            continue;
        }
        let effects = result.unwrap();
        assert!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::ApplyFrames { output, .. } if *output == a))
        );
        assert_eq!(
            effects.contains(&Effect::KeepCrowded { output: b }),
            already_full
        );
        assert_eq!(
            effects
                .iter()
                .any(|effect| matches!(effect, Effect::ApplyFrames { output, .. } if *output == b)),
            !already_full
        );
        assert_eq!(state.effective(Some(a)).layout(), LayoutId::Column);
        assert_eq!(state.effective(Some(b)).layout(), LayoutId::Column);
        for (output, count) in [(a, 3), (b, 4)] {
            if output == b && already_full {
                continue;
            }
            let area = state.output_work_area(output).unwrap();
            let placements = state.placements_for_output(output).unwrap();
            assert_eq!(placements.len(), count);
            for placement in &placements {
                assert!(placement.frame.width() >= minimum, "{placement:?}");
                assert_eq!(area.intersection(placement.frame), Some(placement.frame));
            }
            for (index, first) in placements.iter().enumerate() {
                for second in &placements[index + 1..] {
                    assert!(first.frame.intersection(second.frame).is_none());
                }
            }
            assert_eq!(state.effective(Some(output)).options.main_pane_count, 1);
        }
    }
}

/// The focused output shows `wide` and has room for its two windows only one above the other.
fn state_with_room_for_rows_only(configured: &[LayoutId]) -> Session {
    let mut state = state();
    let minimum = tessera_core::overflow::LearnedMinimum {
        width: 600,
        height: 100,
    };
    for id in [1, 2] {
        state.record_learned_minimum(WindowId::new(id), minimum);
    }
    apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    state.set_configured_layouts(configured.to_vec()).unwrap();
    state
}

#[test]
fn the_layout_cycle_skips_the_layouts_without_room_and_remembers_nothing_of_them() {
    use LayoutId::{Column, Row, Tall, Wide};
    for forward in [true, false] {
        let cycle = Command::CycleLayout { forward };
        let mut skips = state_with_room_for_rows_only(&[Wide, Column, Row, Tall]);
        let mut plain = state_with_room_for_rows_only(&[Wide, Row]);
        for shown in [Row, Wide, Row] {
            let effects = apply_command(&mut skips, cycle.clone()).unwrap();
            assert_eq!(effects, apply_command(&mut plain, cycle.clone()).unwrap());
            assert_eq!(skips.effective(None).layout(), shown, "forward: {forward}");
        }
        skips.set_configured_layouts(vec![Wide, Row]).unwrap();
        assert_eq!(skips, plain);
    }
}

#[test]
fn the_layout_cycle_is_refused_where_no_other_layout_has_room() {
    use LayoutId::{Column, Tall, Wide};
    let mut state = state_with_room_for_rows_only(&[Wide, Column, Tall]);
    for forward in [true, false] {
        let before = state.clone();
        let result = apply_command(&mut state, Command::CycleLayout { forward });
        assert!(matches!(result, Err(CoreError::Layout(error)) if error.is_refusal()));
        assert_eq!(state, before);
    }
}

#[test]
fn a_command_on_a_named_output_is_judged_by_that_output() {
    let (mut state, output) = state_with_an_output_that_refuses();
    let command = Box::new(Command::SelectLayout(LayoutId::Column));
    assert_atomic(
        &mut state,
        Command::OnOutput { output, command },
        CoreError::Layout(LayoutError::DegenerateGeometry),
    );
}

/// A custom layout makes its own frames: what the native layout needs says nothing.
#[test]
fn a_size_command_reaches_a_custom_layout_where_the_native_one_has_no_room() {
    let (mut state, output) = state_with_an_output_that_refuses();
    state
        .record_focus(Some(WindowId::new(3)))
        .expect("focus a known window");
    state.set_layout_choice(Some(output), LayoutChoice::Custom("spiral".to_owned()));
    let effects = apply_command(&mut state, Command::ExpandMain).unwrap();
    let forwarded = |effect: &Effect| matches!(effect, Effect::ForwardToCustomLayout { .. });
    assert!(effects.iter().any(forwarded), "{effects:?}");
}

/// A suspended custom layout arranges nothing: the native layout decides.
#[test]
fn only_a_custom_layout_in_force_is_free_of_the_refusal() {
    let mut state = state_with_room_for_rows_only(&[LayoutId::Wide]);
    state.set_layout_choice(None, LayoutChoice::Custom("spiral".to_owned()));
    // Two main panes of `wide` stand side by side.
    let command = Command::IncreaseMainPaneCount;
    apply_command(&mut state.clone(), command.clone()).unwrap();

    state.update_policy(|policy| policy.custom_layouts = false);
    let refusal = CoreError::Layout(LayoutError::StripFloorsExceedArea {
        axis: tessera_core::layout::SizeAxis::Width,
        first: 0,
        end: 2,
        required: 1200,
        available: 1000,
    });
    assert_atomic(&mut state, command, refusal);
}

#[test]
fn transition_to_floating_layout_ignores_minimum_size_and_preserves_frames() {
    let mut state = state();
    for (index, window) in state.windows.values_mut().enumerate() {
        window.observed.frame = Some(Rect::new(20 + index as i32 * 30, 20, 200, 100).unwrap());
    }
    state.update_policy(|policy| {
        policy.window_minimum_size = tessera_core::layout::WindowMinimumSize {
            width: 1200,
            height: 900,
        }
    });
    let frames: Vec<_> = state
        .windows
        .values()
        .map(|window| window.observed.frame)
        .collect();

    apply_command(&mut state, Command::SelectLayout(LayoutId::Floating)).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Floating);
    for (window, frame) in state.windows.values().zip(frames) {
        assert_eq!(window.observed.frame, frame);
    }
}

#[test]
fn throwing_without_follow_returns_to_source_after_the_upstream_delay() {
    let mut state = state();
    state.update_policy(|policy| policy.follow_space_thrown_windows = false);
    crate::model::commands_support::set_workspaces(&mut state, 2);
    let effects =
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap();
    // The window always reaches the destination.
    assert!(effects.contains(&Effect::SetWindowWorkspace {
        window: WindowId::new(2),
        workspace: WorkspaceId::new(1)
    }));
    // The active space follows the thrown window there, exactly as macOS does
    // when a focused window moves to another space.
    assert!(effects.contains(&Effect::ActivateWorkspace {
        workspace: WorkspaceId::new(1)
    }));
    // The user is brought back to the source one second later.
    assert!(effects.contains(&Effect::ActivateWorkspaceAfter {
        workspace: WorkspaceId::new(0),
        waiting_on: WorkspaceId::new(1),
        delay: THROWN_WINDOW_RETURN_DELAY,
    }));
}

#[test]
fn throwing_with_follow_requests_destination() {
    let mut state = state();
    state.update_policy(|policy| policy.follow_space_thrown_windows = true);
    crate::model::commands_support::set_workspaces(&mut state, 2);
    let effects =
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap();
    assert!(effects.contains(&Effect::SetWindowWorkspace {
        window: WindowId::new(2),
        workspace: WorkspaceId::new(1)
    }));
    assert!(effects.contains(&Effect::ActivateWorkspace {
        workspace: WorkspaceId::new(1)
    }));
    // The user stays where the window went: nothing is scheduled.
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::ActivateWorkspaceAfter { .. }))
    );
}

#[test]
fn moving_to_a_monitor_follows_the_focus_only_when_the_flag_is_set() {
    // (follow flag, window left focused afterwards)
    for (follow, active) in [(false, 2), (true, 1)] {
        let mut state = state();
        state.update_policy(|policy| policy.follow_monitor_thrown_windows = follow);
        let command = Command::MoveWindowToOutput {
            window: WindowId::new(1),
            output: OutputId::new(1),
        };
        let effects = apply_command(&mut state, command).unwrap();
        let moved = effects
            .iter()
            .position(|effect| {
                *effect
                    == Effect::MoveWindowToOutput {
                        window: WindowId::new(1),
                        output: OutputId::new(1),
                    }
            })
            .unwrap_or_else(|| panic!("follow={follow}: the window reaches the monitor"));
        let focus = Effect::FocusWindow {
            window: WindowId::new(1),
        };
        let focused = effects.iter().position(|effect| *effect == focus);
        if follow {
            let focused = focused.expect("focus follows the window");
            assert!(moved < focused);
        } else {
            assert_eq!(
                focused, None,
                "follow=false must not focus the moved window"
            );
        }
        assert_eq!(
            state.active_window(),
            Some(WindowId::new(active)),
            "follow={follow}"
        );
    }
}

#[test]
fn the_delayed_return_never_precedes_the_immediate_activation() {
    let mut state = state();
    state.update_policy(|policy| policy.follow_space_thrown_windows = false);
    crate::model::commands_support::set_workspaces(&mut state, 2);
    let effects =
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap();
    let follow = effects
        .iter()
        .position(|effect| matches!(effect, Effect::ActivateWorkspace { .. }))
        .expect("the active space follows the thrown window");
    let back = effects
        .iter()
        .position(|effect| matches!(effect, Effect::ActivateWorkspaceAfter { .. }))
        .expect("the user is brought back to the source");
    assert!(follow < back, "the return must not cancel the follow");
}

#[test]
fn workspace_throw_is_global_bounded_and_does_not_switch_workspace() {
    let mut state = state();
    assert_atomic(
        &mut state,
        Command::ThrowWorkspace(WorkspaceTarget::Right),
        CoreError::WorkspaceTopologyUnavailable,
    );
    crate::model::commands_support::set_workspaces(&mut state, 2);
    assert_eq!(
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Left)).unwrap(),
        Vec::<Effect>::new()
    );
    let effects =
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap();
    assert_eq!(
        effects[0],
        Effect::SetWindowWorkspace {
            window: WindowId::new(2),
            workspace: WorkspaceId::new(1)
        }
    );
    assert_eq!(state.workspace, WorkspaceId::new(0));
    assert_eq!(state.active_window(), None);
    assert_eq!(
        state.window(WindowId::new(2)).unwrap().observed.membership,
        tessera_core::observed::WindowMembership::One(WorkspaceId::new(1))
    );
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    assert_atomic(
        &mut state,
        Command::ThrowWorkspace(WorkspaceTarget::Index(2)),
        CoreError::InvalidWorkspace(2),
    );
}

#[test]
fn transfers_respect_source_and_destination_scope_without_mutation() {
    use tessera_core::model::TilingScope;
    let mut state = state();
    state.update_policy(|policy| policy.scope = TilingScope::Output(OutputId::new(0)));
    assert_no_write(
        &mut state,
        Command::ThrowScreen(ScreenTarget::Next),
        vec![Effect::LeaveUntouched {
            output: OutputId::new(1),
        }],
    );
    state.update_policy(|policy| policy.scope = TilingScope::Output(OutputId::new(1)));
    assert_no_write(
        &mut state,
        Command::ThrowWorkspace(WorkspaceTarget::Right),
        vec![Effect::LeaveUntouched {
            output: OutputId::new(0),
        }],
    );
}

#[test]
fn swap_main_remembers_previous_main_not_previous_focus() {
    let mut state = state();
    // The initial main has no previous main: do not guess a secondary window.
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    assert_eq!(
        apply_command(&mut state, Command::SwapMain).unwrap(),
        Vec::<Effect>::new()
    );
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(2)))).unwrap();
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(2))
    );
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(1))
    );
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn focus_memory_is_scoped_and_removed_windows_are_not_resurrected() {
    let mut state = state();
    apply_command(&mut state, Command::FocusMain).unwrap();
    apply_command(&mut state, Command::RemoveWindow(WindowId::new(2))).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
    apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(4)))).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(4)));
}

#[test]
fn runtime_toggles_and_forwarding_are_explicit_effects() {
    let mut state = state();
    assert_eq!(
        apply_command(&mut state, Command::ToggleFocusFollowsMouse).unwrap(),
        vec![Effect::SetFocusFollowsMouse { enabled: true }]
    );
    assert_eq!(
        apply_command(&mut state, Command::ToggleFocusFollowsMouse).unwrap(),
        vec![Effect::SetFocusFollowsMouse { enabled: false }]
    );
    apply_command(&mut state, Command::ToggleNewWindowsToMain).unwrap();
    assert!(state.policy.new_windows_to_main);
    assert_eq!(
        apply_command(&mut state, Command::Relaunch).unwrap(),
        vec![Effect::Relaunch]
    );
    assert_eq!(
        apply_command(&mut state, Command::ReevaluateWindows).unwrap(),
        vec![Effect::ReevaluateWindows]
    );
    for command in [
        CustomCommand::Command1,
        CustomCommand::Command2,
        CustomCommand::Command3,
        CustomCommand::Command4,
    ] {
        assert_eq!(
            apply_command(&mut state, Command::CustomLayoutCommand(command)).unwrap(),
            vec![Effect::ForwardToCustomLayout {
                command: command.into(),
                output: OutputId::new(0),
                workspace: WorkspaceId::new(0)
            }]
        );
    }
}

#[test]
fn resize_step_is_configurable_validated_and_layout_options_survive_switching() {
    let mut state = state();
    state.set_resize_step(0.12).unwrap();
    apply_command(&mut state, Command::ExpandMain).unwrap();
    assert!((state.effective(None).options.main_pane_ratio - 0.62).abs() < 1e-9);
    apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    apply_command(&mut state, Command::ShrinkMain).unwrap();
    apply_command(&mut state, Command::SelectLayout(LayoutId::Tall)).unwrap();
    assert!((state.effective(None).options.main_pane_ratio - 0.62).abs() < 1e-9);
    for step in [f64::NAN, f64::INFINITY, -0.1, 0.0, 1.01] {
        assert_eq!(
            state.set_resize_step(step),
            Err(CoreError::InvalidResizeStep)
        );
        assert_eq!(state.policy.resize_step, 0.12);
    }
}

#[test]
fn workspace_layout_and_options_survive_round_trip() {
    let mut state = state();
    apply_command(&mut state, Command::ExpandMain).unwrap();
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();
    apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(0))).unwrap();
    assert_eq!(state.effective(None).layout(), LayoutId::Tall);
    assert!((state.effective(None).options.main_pane_ratio - 0.55).abs() < 1e-9);
}

#[test]
fn navigation_still_works_while_tiling_is_paused() {
    let mut state = state();
    apply_command(&mut state, Command::DisableTiling).unwrap();
    apply_command(&mut state, Command::FocusMain).unwrap();
    apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

#[test]
fn previous_main_tracks_other_swap_commands_and_front_insertion() {
    let mut state = state();
    apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(1))
    );
    state.update_policy(|policy| policy.new_windows_to_main = true);
    let mut new_window = state.window(WindowId::new(1)).unwrap().clone();
    new_window.observed.id = WindowId::new(5);
    apply_command(&mut state, Command::AddWindow(Box::new(new_window))).unwrap();
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(5)))).unwrap();
    apply_command(&mut state, Command::SwapMain).unwrap();
    assert_eq!(
        state
            .area_members(state.workspace, OutputId::new(0))
            .first()
            .copied(),
        Some(WindowId::new(1))
    );
}

#[test]
fn independent_layout_memory_never_leaks_between_outputs() {
    use tessera_core::model::ArrangementMode;
    let mut state = state();
    apply_command(
        &mut state,
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    )
    .unwrap();
    apply_command(&mut state, Command::ExpandMain).unwrap();
    apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    apply_command(&mut state, Command::ShrinkMain).unwrap();
    apply_command(&mut state, Command::SelectLayout(LayoutId::Tall)).unwrap();
    assert!(
        (state.layouts()[&state.layout_slot(Some(OutputId::new(0)))]
            .options
            .main_pane_ratio
            - 0.55)
            .abs()
            < 1e-9
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OutputId::new(1)))]
            .options
            .main_pane_ratio,
        0.5
    );
}

#[test]
fn margins_on_negative_origin_outputs_survive_throw_and_layout_switch() {
    use tessera_core::geometry::Insets;
    use tessera_core::layout::WindowFrameMargins;
    let mut state = state();
    state.set_work_area(OutputId::new(1), Rect::new(-1201, -101, 1201, 901).unwrap());
    state.update_policy(|policy| {
        policy.screen_padding.insets = Insets {
            left: 11,
            top: 3,
            right: 17,
            bottom: 5,
        };
    });
    state.update_policy(|policy| {
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 7,
        }
    });
    apply_command(&mut state, Command::ThrowScreen(ScreenTarget::Next)).unwrap();
    for layout in [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Bsp,
        LayoutId::Maximized,
    ] {
        apply_command(&mut state, Command::SelectLayout(layout)).unwrap();
        for placement in state.placements_for_output(OutputId::new(1)).unwrap() {
            let area = state
                .output_work_area(OutputId::new(1))
                .unwrap()
                .inset(state.policy.screen_padding.insets)
                .unwrap();
            assert_eq!(area.intersection(placement.frame), Some(placement.frame));
        }
    }
}

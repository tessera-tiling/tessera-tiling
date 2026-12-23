// SPDX-License-Identifier: GPL-3.0-or-later
//! Runtime toggles and the tiling toggle.

use crate::native_commands::commands_support::{A, B, placements, state, window_on};
use tessera_core::commands::{Command, Effect, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{Session, WorkspaceId};

#[test]
fn focus_follows_mouse_toggles_state_and_reports_the_new_value() {
    let mut state = state();
    assert!(!state.policy.focus_follows_mouse);
    for expected in [true, false, true] {
        let effects = apply_command(&mut state, Command::ToggleFocusFollowsMouse)
            .unwrap()
            .effects;
        assert_eq!(
            effects,
            vec![Effect::SetFocusFollowsMouse { enabled: expected }]
        );
        assert_eq!(state.policy.focus_follows_mouse, expected);
    }
}

#[test]
fn focus_follows_mouse_works_without_windows_or_outputs() {
    let mut state = Session::default();
    let effects = apply_command(&mut state, Command::ToggleFocusFollowsMouse)
        .unwrap()
        .effects;
    assert_eq!(
        effects,
        vec![Effect::SetFocusFollowsMouse { enabled: true }]
    );
}

#[test]
fn relaunch_emits_one_effect_and_leaves_state_untouched() {
    let mut state = state();
    let before = state.clone();
    assert_eq!(
        apply_command(&mut state, Command::Relaunch)
            .unwrap()
            .effects,
        vec![Effect::Relaunch]
    );
    assert_eq!(state, before);
}

#[test]
fn reevaluating_keeps_manual_adjustments() {
    let mut state = state();
    state.set_output_layout(A, LayoutId::Bsp);
    state.sync_bsp_trees();
    let bsp_ratios = |state: &Session| {
        state
            .areas
            .iter()
            .filter_map(|(key, area)| area.bsp.as_ref().map(|tree| (*key, tree.split_ratios())))
            .collect::<std::collections::BTreeMap<_, _>>()
    };

    // A manual BSP resize and a manual main-pane ratio.
    let frame = state
        .placements_for_output(A)
        .unwrap()
        .into_iter()
        .find(|placement| placement.window == WindowId::new(1))
        .unwrap()
        .frame;
    let target = Rect::new(frame.x(), frame.y(), frame.width() - 100, frame.height()).unwrap();
    assert!(state.resize_bsp_split(WindowId::new(1), target));
    apply_command(&mut state, Command::SetMainPaneRatio(0.7)).unwrap();
    let ratios_before = bsp_ratios(&state);
    assert!(ratios_before.values().flatten().any(|ratio| *ratio != 500));
    let options_before = state.effective(None).options;

    let effects = apply_command(&mut state, Command::ReevaluateWindows)
        .unwrap()
        .effects;

    assert_eq!(effects, vec![Effect::ReevaluateWindows]);
    assert_eq!(state.effective(None).options, options_before);
    state.sync_bsp_trees();
    assert_eq!(bsp_ratios(&state), ratios_before);
}

#[test]
fn new_windows_to_main_toggle_round_trips_and_is_a_noop_effect() {
    let mut state = state();
    assert!(!state.policy.new_windows_to_main);
    assert_eq!(
        apply_command(&mut state, Command::ToggleNewWindowsToMain)
            .unwrap()
            .effects,
        vec![Effect::SetNewWindowsToMain { enabled: true }]
    );
    assert!(state.policy.new_windows_to_main);
    assert_eq!(
        apply_command(&mut state, Command::ToggleNewWindowsToMain)
            .unwrap()
            .effects,
        vec![Effect::SetNewWindowsToMain { enabled: false }]
    );
    assert!(!state.policy.new_windows_to_main);
}

#[test]
fn new_windows_to_main_inserts_at_front_only_when_enabled() {
    let mut state = state();
    apply_command(
        &mut state,
        Command::AddWindow(Box::new(window_on(10, A, WorkspaceId::new(0)))),
    )
    .unwrap();
    assert_eq!(
        state.area_members(state.workspace, A).last().copied(),
        Some(WindowId::new(10))
    );

    apply_command(&mut state, Command::ToggleNewWindowsToMain).unwrap();
    apply_command(
        &mut state,
        Command::AddWindow(Box::new(window_on(11, A, WorkspaceId::new(0)))),
    )
    .unwrap();
    assert_eq!(state.area_members(state.workspace, A)[0], WindowId::new(11));
    assert_eq!(placements(&state, A)[0], WindowId::new(11));
}

#[test]
fn new_windows_to_main_toggle_needs_no_windows_outputs_or_tiling() {
    let mut state = {
        let mut fixture = Session::default();
        fixture.update_policy(|policy| policy.tiling_enabled = false);
        fixture
    };
    for expected in [true, false, true] {
        assert_eq!(
            apply_command(&mut state, Command::ToggleNewWindowsToMain)
                .unwrap()
                .effects,
            vec![Effect::SetNewWindowsToMain { enabled: expected }]
        );
        assert_eq!(state.policy.new_windows_to_main, expected);
    }
}

#[test]
fn new_windows_to_main_toggle_does_not_reorder_or_retile_existing_windows() {
    let mut state = state();
    let before = state.windows.clone();
    apply_command(&mut state, Command::ToggleNewWindowsToMain).unwrap();
    assert_eq!(state.windows, before);
}

// --- Tiling toggle ---------------------------------------------------------

#[test]
fn toggle_tiling_off_stops_placing_and_on_restores_the_same_layout() {
    let mut state = state();
    let tiled_a = placements(&state, A);
    let tiled_b = placements(&state, B);
    assert_eq!(tiled_a.len(), 3);
    let layout = state.effective(None).layout();
    let options = state.effective(None).options;

    // Off: nothing is placed and nothing is retiled.
    assert_eq!(
        apply_command(&mut state, Command::ToggleTiling)
            .unwrap()
            .effects,
        vec![Effect::SetTilingEnabled { enabled: false }]
    );
    assert!(!state.policy.tiling_enabled);
    assert!(placements(&state, A).is_empty());
    assert!(placements(&state, B).is_empty());

    // On: every output is retiled with the pre-toggle geometry and the
    // layout, options and window set were left untouched.
    let effects = apply_command(&mut state, Command::ToggleTiling)
        .unwrap()
        .effects;
    assert!(state.policy.tiling_enabled);
    assert_eq!(
        effects.len(),
        3,
        "SetTilingEnabled + one Retile per output: {effects:?}"
    );
    assert_eq!(effects[0], Effect::SetTilingEnabled { enabled: true });
    for output in [A, B] {
        assert!(effects.contains(&Effect::Retile { output }));
    }
    assert_eq!(placements(&state, A), tiled_a);
    assert_eq!(placements(&state, B), tiled_b);
    assert_eq!(state.effective(None).layout(), layout);
    assert_eq!(state.effective(None).options, options);
}

#[test]
fn enable_and_disable_tiling_are_idempotent_and_agree_with_the_toggle() {
    let mut state = state();
    apply_command(&mut state, Command::DisableTiling).unwrap();
    apply_command(&mut state, Command::DisableTiling).unwrap();
    assert!(!state.policy.tiling_enabled);
    apply_command(&mut state, Command::ToggleTiling).unwrap();
    assert!(state.policy.tiling_enabled);
    let effects = apply_command(&mut state, Command::EnableTiling)
        .unwrap()
        .effects;
    assert!(state.policy.tiling_enabled);
    assert_eq!(effects.len(), 3); // SetTilingEnabled + 2 Retiles
}

#[test]
fn toggle_replaces_policy_and_emits_save_effect() {
    let mut state = state();
    let before = std::sync::Arc::clone(&state.policy);
    let effects = apply_command(&mut state, Command::ToggleFocusFollowsMouse)
        .unwrap()
        .effects;
    assert!(!std::sync::Arc::ptr_eq(&before, &state.policy));
    assert!(!before.focus_follows_mouse);
    assert!(state.policy.focus_follows_mouse);
    assert_eq!(
        effects,
        vec![Effect::SetFocusFollowsMouse { enabled: true }]
    );

    let before_main = std::sync::Arc::clone(&state.policy);
    let effects = apply_command(&mut state, Command::ToggleNewWindowsToMain)
        .unwrap()
        .effects;
    assert!(!std::sync::Arc::ptr_eq(&before_main, &state.policy));
    assert!(state.policy.new_windows_to_main);
    assert_eq!(effects, vec![Effect::SetNewWindowsToMain { enabled: true }]);
}

#[test]
fn policy_is_shared_not_cloned_by_apply_command() {
    let mut state = state();
    let before = std::sync::Arc::clone(&state.policy);

    let effects = apply_command(&mut state, Command::FocusMain)
        .unwrap()
        .effects;
    assert!(!effects.is_empty());
    assert!(std::sync::Arc::ptr_eq(&before, &state.policy));

    let err = apply_command(&mut state, Command::FocusWindow(WindowId::new(999))).unwrap_err();
    assert_eq!(
        err,
        tessera_core::CoreError::UnknownWindow(WindowId::new(999))
    );
    assert!(std::sync::Arc::ptr_eq(&before, &state.policy));
}

#[test]
fn enabling_tiling_plans_overflow_after_the_switch_and_limit() {
    for command in [Command::EnableTiling, Command::ToggleTiling] {
        let mut state = state();
        apply_command(&mut state, Command::DisableTiling).unwrap();
        state.update_policy(|policy| policy.window_max_count = 1);
        let effects = apply_command(&mut state, command).unwrap().effects;
        assert_eq!(effects[0], Effect::SetTilingEnabled { enabled: true });
        assert!(matches!(effects[1], Effect::MinimizeWindow { .. }));
        for output in [A, B] {
            assert!(effects.contains(&Effect::Retile { output }));
        }
    }
}

#[test]
fn enabling_tiling_with_impossible_minimums_defers_placement_to_overflow() {
    for command in [Command::EnableTiling, Command::ToggleTiling] {
        let mut state = state();
        apply_command(&mut state, Command::DisableTiling).unwrap();
        state.update_policy(|policy| {
            policy.window_minimum_size = tessera_core::layout::WindowMinimumSize {
                width: 10_000,
                height: 10_000,
            }
        });
        let effects = apply_command(&mut state, command).unwrap().effects;
        assert_eq!(effects[0], Effect::SetTilingEnabled { enabled: true });
        for output in [A, B] {
            assert!(effects.contains(&Effect::Retile { output }));
        }
    }
}

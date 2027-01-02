// SPDX-License-Identifier: GPL-3.0-or-later
//! Window max-count commands.

use crate::native_commands::commands_support::{A, B, placements, state};
use tessera_core::commands::{Command, Effect, apply_command};
use tessera_core::layout::WindowId;
use tessera_core::model::{TilingScope, WorkspaceId};

#[test]
fn increase_window_max_count_retiles_every_output_with_the_cap() {
    let mut state = state();
    assert_eq!(placements(&state, A).len(), 3);

    let effects = apply_command(&mut state, Command::IncreaseWindowMaxCount)
        .unwrap()
        .effects;
    assert_eq!(state.policy.window_max_count, 1);
    let apply_frames: Vec<_> = effects
        .iter()
        .filter(|e| matches!(e, Effect::ApplyFrames { .. }))
        .collect();
    assert_eq!(apply_frames.len(), 2, "one ApplyFrames per output");
    match apply_frames[0] {
        Effect::ApplyFrames { output, placements } => {
            assert_eq!(*output, A);
            assert_eq!(placements.len(), 1);
            assert_eq!(placements[0].window, WindowId::new(1));
        }
        other => panic!("unexpected effect {other:?}"),
    }

    apply_command(&mut state, Command::IncreaseWindowMaxCount).unwrap();
    assert_eq!(
        placements(&state, A),
        vec![WindowId::new(1), WindowId::new(3)]
    );
    assert_eq!(placements(&state, B), vec![WindowId::new(4)]);
}

/// `window-max-count` is `0` for "unlimited" upstream, so decrementing from `1`
/// must land on `0` and restore unlimited tiling.
///
/// Reference:
///  returns `nil` when the stored value is
/// `0`, and  computes
/// `max(0, currentCount - 1)`, so `1` decrements to `0` (unlimited) and an
/// already-unlimited count stays at `0`.
#[test]
fn decrease_window_max_count_from_one_returns_to_unlimited() {
    let mut state = state();
    state.update_policy(|policy| policy.window_max_count = 1);
    assert_eq!(
        placements(&state, A).len(),
        1,
        "the cap hides the extra windows"
    );

    apply_command(&mut state, Command::DecreaseWindowMaxCount).unwrap();

    assert_eq!(state.policy.window_max_count, 0, "0 means unlimited");
    assert_eq!(
        placements(&state, A).len(),
        3,
        "unlimited tiling is restored"
    );
}

/// Decrementing an already-unlimited count keeps it unlimited, matching the
/// upstream `max(0, currentCount - 1)` clamp.
#[test]
fn decrease_window_max_count_keeps_unlimited_unlimited() {
    let mut state = state();
    assert_eq!(state.policy.window_max_count, 0);
    apply_command(&mut state, Command::DecreaseWindowMaxCount).unwrap();
    assert_eq!(state.policy.window_max_count, 0);
    assert_eq!(placements(&state, A).len(), 3);
}

#[test]
fn window_max_count_only_touches_in_scope_outputs() {
    let mut state = state();
    state.update_policy(|policy| policy.scope = TilingScope::Output(B));
    let effects = apply_command(&mut state, Command::IncreaseWindowMaxCount)
        .unwrap()
        .effects;
    assert_eq!(effects.len(), 1);
    assert!(matches!(effects[0], Effect::ApplyFrames { output, .. } if output == B));
}

#[test]
fn window_max_count_while_tiling_disabled_emits_noop_but_keeps_the_value() {
    let mut state = state();
    apply_command(&mut state, Command::DisableTiling).unwrap();
    let effects = apply_command(&mut state, Command::IncreaseWindowMaxCount)
        .unwrap()
        .effects;
    assert_eq!(effects, Vec::<Effect>::new());
    assert_eq!(state.policy.window_max_count, 1);
}

#[test]
fn window_max_count_ignores_floating_windows_when_capping() {
    let mut state = state();
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);
    state.update_policy(|policy| policy.window_max_count = 1);
    assert_eq!(placements(&state, A), vec![WindowId::new(2)]);
}

#[test]
fn window_max_count_does_not_count_other_workspaces() {
    let mut state = state();
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .observed
        .membership = tessera_core::observed::WindowMembership::One(WorkspaceId::new(1));
    state.update_policy(|policy| policy.window_max_count = 2);
    assert_eq!(
        placements(&state, A),
        vec![WindowId::new(2), WindowId::new(3)]
    );
}

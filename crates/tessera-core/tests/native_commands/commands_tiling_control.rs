// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for tiling control commands, state preservation, and window limit bounds.

use tessera_core::commands::{Command, apply_command};
use tessera_core::model::Session;

#[test]
fn test_tiling_toggle_and_window_max_count() {
    let mut state = Session::default();
    assert!(state.policy.tiling_enabled);
    apply_command(&mut state, Command::ToggleTiling).unwrap();
    assert!(!state.policy.tiling_enabled);
    apply_command(&mut state, Command::IncreaseWindowMaxCount).unwrap();
    assert_eq!(state.policy.window_max_count, 1);
}

#[test]
fn test_tiling_enable_disable_state_preservation() {
    let mut state = Session::default();
    assert!(state.policy.tiling_enabled);

    // Explicit disable command preserves state
    apply_command(&mut state, Command::DisableTiling).unwrap();
    assert!(!state.policy.tiling_enabled);

    // Repeated disable preserves disabled state
    apply_command(&mut state, Command::DisableTiling).unwrap();
    assert!(!state.policy.tiling_enabled);

    // Explicit enable command restores tiling
    apply_command(&mut state, Command::EnableTiling).unwrap();
    assert!(state.policy.tiling_enabled);

    // Repeated enable preserves enabled state
    apply_command(&mut state, Command::EnableTiling).unwrap();
    assert!(state.policy.tiling_enabled);

    // Toggle flips state again
    apply_command(&mut state, Command::ToggleTiling).unwrap();
    assert!(!state.policy.tiling_enabled);
}

#[test]
fn test_window_max_count_bounds_and_defaults() {
    let mut state = Session::default();
    // Default window_max_count must be 0 (unlimited)
    assert_eq!(state.policy.window_max_count, 0);

    // Increment increases limit
    apply_command(&mut state, Command::IncreaseWindowMaxCount).unwrap();
    assert_eq!(state.policy.window_max_count, 1);
    apply_command(&mut state, Command::IncreaseWindowMaxCount).unwrap();
    assert_eq!(state.policy.window_max_count, 2);

    // Decrement decreases limit
    apply_command(&mut state, Command::DecreaseWindowMaxCount).unwrap();
    assert_eq!(state.policy.window_max_count, 1);
    apply_command(&mut state, Command::DecreaseWindowMaxCount).unwrap();
    assert_eq!(state.policy.window_max_count, 0);

    // Decrement at lower bound (0) clamps to 0 without underflow
    apply_command(&mut state, Command::DecreaseWindowMaxCount).unwrap();
    assert_eq!(state.policy.window_max_count, 0);
}

#[test]
fn restore_window_positions_disables_before_restoring_even_when_repeated() {
    use tessera_core::commands::Effect;
    let mut s = Session::default();
    for _ in 0..2 {
        let mut expected = apply_command(&mut s.clone(), Command::DisableTiling).unwrap();
        expected.effects.push(Effect::RestoreWindowPositions);
        assert_eq!(
            apply_command(&mut s, Command::RestoreWindowPositions).unwrap(),
            expected
        );
        assert!(!s.policy.tiling_enabled);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests for circular focus and swap commands across window counts and edge cases.

use crate::native_commands::commands_support::apply_and_confirm as apply_command;
use tessera_core::commands::{Command, Direction, Effect};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session, TilingScope, WorkspaceId};
use tessera_core::observed::Window;

const OUTPUT: OutputId = OutputId::new(0);

fn sample_window(id: u64, output: OutputId) -> Window {
    let mut w = Window::new(WindowId::new(id), output, WorkspaceId::new(0));
    w.observed.identity.instance = "test".into();
    w.observed.identity.class = "Test".into();
    w.observed.client = Rect::new(0, 0, 800, 600);
    w
}

fn setup_state(window_count: usize) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, Rect::new(0, 0, 1920, 1080).unwrap());
    for i in 1..=window_count {
        let w = sample_window(i as u64, OUTPUT);
        state.windows.insert(w.id(), w);
    }
    if window_count > 0 {
        state
            .record_focus(Some(WindowId::new(1)))
            .expect("focus a known window");
    }
    state
}

/// Window order after a swap; panics on any effect other than a single `ApplyFrames`.
fn swapped_order(effects: &[Effect]) -> Vec<WindowId> {
    match effects {
        [Effect::ApplyFrames { placements, .. }] => placements.iter().map(|p| p.window).collect(),
        other => panic!("expected exactly one ApplyFrames, got {other:?}"),
    }
}

#[test]
fn test_circular_focus_and_swap_zero_windows() {
    let mut state = setup_state(0);

    // Focus on 0 windows returns Noop without panic or empty effects.
    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, Vec::<Effect>::new());
    assert_eq!(state.active_window(), None);

    let effects = apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, Vec::<Effect>::new());
    assert_eq!(state.active_window(), None);

    // Swap on 0 windows returns Noop without panic or empty effects.
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(effects, Vec::<Effect>::new());

    let effects = apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, Vec::<Effect>::new());

    // Test with completely uninitialized work area / outputs.
    let mut empty_state = Session::default();
    let effects = apply_command(&mut empty_state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, Vec::<Effect>::new());
    let effects = apply_command(&mut empty_state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(effects, Vec::<Effect>::new());
}

#[test]
fn test_circular_focus_and_swap_one_window() {
    let mut state = setup_state(1);
    let win1 = WindowId::new(1);

    // Focus CW wraps to itself.
    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win1 }]);
    assert_eq!(state.active_window(), Some(win1));

    // Focus CCW wraps to itself.
    let effects = apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win1 }]);
    assert_eq!(state.active_window(), Some(win1));

    // Swap CW with single window recomputes frames and preserves single window.
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(effects.len(), 1);
    assert!(
        matches!(&effects[0], Effect::ApplyFrames { output, placements } if *output == OUTPUT && placements.len() == 1 && placements[0].window == win1)
    );
    assert_eq!(state.active_window(), Some(win1));

    // Swap CCW with single window recomputes frames cleanly.
    let effects = apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects.len(), 1);
    assert!(
        matches!(&effects[0], Effect::ApplyFrames { output, placements } if *output == OUTPUT && placements.len() == 1 && placements[0].window == win1)
    );
    assert_eq!(state.active_window(), Some(win1));
}

#[test]
fn test_circular_focus_and_swap_two_windows() {
    let mut state = setup_state(2);
    let win1 = WindowId::new(1);
    let win2 = WindowId::new(2);

    // Focus CW: 1 -> 2
    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win2 }]);
    assert_eq!(state.active_window(), Some(win2));

    // Focus CW again: 2 -> 1 (wrap-around)
    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win1 }]);
    assert_eq!(state.active_window(), Some(win1));

    // Focus CCW: 1 -> 2 (wrap-around)
    let effects = apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win2 }]);
    assert_eq!(state.active_window(), Some(win2));

    // Focus CCW again: 2 -> 1
    let effects = apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win1 }]);
    assert_eq!(state.active_window(), Some(win1));

    // Swap CW: window 1 and window 2 swap places.
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(effects.len(), 1);
    assert_eq!(swapped_order(&effects), vec![win2, win1]);
    // Active window stays window 1.
    assert_eq!(state.active_window(), Some(win1));

    // Swap CW again: window 1 and window 2 swap back to [1, 2].
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(effects.len(), 1);
    assert_eq!(swapped_order(&effects), vec![win1, win2]);
    assert_eq!(state.active_window(), Some(win1));

    // Swap CCW: window 1 and window 2 swap places again.
    let effects = apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects.len(), 1);
    assert_eq!(swapped_order(&effects), vec![win2, win1]);
    assert_eq!(state.active_window(), Some(win1));
}

#[test]
fn test_circular_focus_and_swap_four_windows() {
    let mut state = setup_state(4);
    let win1 = WindowId::new(1);
    let win2 = WindowId::new(2);
    let win3 = WindowId::new(3);
    let win4 = WindowId::new(4);

    // Full CW focus cycle: 1 -> 2 -> 3 -> 4 -> 1
    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win2 }]);
    assert_eq!(state.active_window(), Some(win2));

    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win3 }]);
    assert_eq!(state.active_window(), Some(win3));

    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win4 }]);
    assert_eq!(state.active_window(), Some(win4));

    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win1 }]);
    assert_eq!(state.active_window(), Some(win1));

    // Full CCW focus cycle: 1 -> 4 -> 3 -> 2 -> 1
    let effects = apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win4 }]);
    assert_eq!(state.active_window(), Some(win4));

    let effects = apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win3 }]);
    assert_eq!(state.active_window(), Some(win3));

    let effects = apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win2 }]);
    assert_eq!(state.active_window(), Some(win2));

    let effects = apply_command(&mut state, Command::Focus(Direction::CounterClockwise)).unwrap();
    assert_eq!(effects, vec![Effect::FocusWindow { window: win1 }]);
    assert_eq!(state.active_window(), Some(win1));

    // CW Swap cycle: start with [1, 2, 3, 4], active = 1
    // Swap 1 CW (with neighbor at pos 1 = win2) -> [2, 1, 3, 4]
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(swapped_order(&effects), vec![win2, win1, win3, win4]);
    assert_eq!(state.active_window(), Some(win1));

    // Swap 1 CW again (with neighbor at pos 2 = win3) -> [2, 3, 1, 4]
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(swapped_order(&effects), vec![win2, win3, win1, win4]);
    assert_eq!(state.active_window(), Some(win1));

    // Swap 1 CW again (with neighbor at pos 3 = win4) -> [2, 3, 4, 1]
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(swapped_order(&effects), vec![win2, win3, win4, win1]);
    assert_eq!(state.active_window(), Some(win1));

    // Swap 1 CW wrap-around (with neighbor at pos 0 = win2) -> [1, 3, 4, 2]
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(swapped_order(&effects), vec![win1, win3, win4, win2]);
    assert_eq!(state.active_window(), Some(win1));

    // Reset state for CCW swap testing
    let mut state = setup_state(4);

    // Swap 1 CCW wrap-around (neighbor at pos 3 = win4) -> [4, 2, 3, 1]
    let effects = apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
    assert_eq!(swapped_order(&effects), vec![win4, win2, win3, win1]);
    assert_eq!(state.active_window(), Some(win1));

    // Swap 1 CCW again (win1 is at pos 3, neighbor at pos 2 = win3) -> [4, 2, 1, 3]
    let effects = apply_command(&mut state, Command::Swap(Direction::CounterClockwise)).unwrap();
    assert_eq!(swapped_order(&effects), vec![win4, win2, win1, win3]);
    assert_eq!(state.active_window(), Some(win1));
}

#[test]
fn test_focus_and_swap_with_initially_unfocused_state() {
    let mut state = setup_state(3);
    state.record_focus(None).expect("focus a known window");

    // Focuses the first screen,
    // without skipping its first window when there is no active window.
    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(
        effects,
        vec![Effect::FocusWindow {
            window: WindowId::new(1)
        }]
    );
    assert_eq!(state.active_window(), Some(WindowId::new(1)));

    state.record_focus(None).expect("focus a known window");
    //  resets focus instead of swapping
    // an arbitrarily chosen window when focus is absent.
    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(
        effects,
        vec![Effect::FocusWindow {
            window: WindowId::new(1)
        }]
    );
    assert_eq!(
        state.area_members(state.workspace, OUTPUT),
        vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)]
    );
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
}

#[test]
fn test_focus_and_swap_respects_scope() {
    let mut state = Session::default();
    let out_a = OutputId::new(0);
    let out_b = OutputId::new(1);
    state.set_work_area(out_a, Rect::new(0, 0, 1000, 800).unwrap());
    state.set_work_area(out_b, Rect::new(1000, 0, 1000, 800).unwrap());

    let w1 = sample_window(1, out_a);
    let w2 = sample_window(2, out_b);
    state.windows.insert(w1.id(), w1);
    state.windows.insert(w2.id(), w2);
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");

    // Restrict scope to Output A only.
    state.update_policy(|policy| policy.scope = TilingScope::Output(out_a));

    // Active window is on Output B (out of scope). Focus and swap must return LeaveUntouched.
    let effects = apply_command(&mut state, Command::Focus(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::LeaveUntouched { output: out_b }]);
    assert_eq!(state.active_window(), Some(WindowId::new(2)));

    let effects = apply_command(&mut state, Command::Swap(Direction::Clockwise)).unwrap();
    assert_eq!(effects, vec![Effect::LeaveUntouched { output: out_b }]);
    assert_eq!(state.active_window(), Some(WindowId::new(2)));
}

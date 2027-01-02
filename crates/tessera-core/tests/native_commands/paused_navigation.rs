// SPDX-License-Identifier: GPL-3.0-or-later
//! Directional commands on observed windows.

use crate::native_commands::commands_support::{A, B, apply_and_confirm, window_on};
use tessera_core::commands::{CardinalDirection as Key, Command, Effect};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::{Observed, Window};

fn at(id: u64, output: OutputId, x: i32, y: i32) -> Window {
    let mut window = window_on(id, output, WorkspaceId::new(0));
    window.observed.frame = Rect::new(x, y, 100, 100);
    window
}

fn paused(others: impl IntoIterator<Item = Window>) -> Session {
    let mut state = Session::default();
    state.update_policy(|p| p.tiling_enabled = false);
    state.set_work_area(A, Rect::new(0, 0, 1000, 800).unwrap());
    for w in std::iter::once(at(1, A, 400, 300)).chain(others) {
        if w.output() == B {
            state.set_work_area(B, Rect::new(1000, 0, 1000, 800).unwrap());
        }
        state.windows.insert(w.id(), w);
    }
    state.record_focus(Some(WindowId::new(1))).unwrap();
    state
}

fn focus(mut state: Session, key: Key, id: u64) {
    let effects = apply_and_confirm(&mut state, Command::FocusCardinal(key)).unwrap();
    let window = WindowId::new(id);
    assert_eq!(state.active_window(), Some(window));
    if id == 1 {
        assert!(effects.is_empty(), "{effects:?}");
    } else {
        assert_eq!(effects, [Effect::FocusWindow { window }]);
    }
}

#[test]
fn each_direction_reaches_a_window_without_moving_it() {
    for (key, x, y) in [
        (Key::Left, 200, 300),
        (Key::Right, 600, 300),
        (Key::Up, 400, 100),
        (Key::Down, 400, 500),
    ] {
        focus(paused([at(2, A, x, y)]), key, 2);
    }
}

#[test]
fn same_monitor_ranks_along_then_across_before_crossing() {
    focus(
        paused([
            at(2, A, 600, 300),
            at(3, A, 550, 650),
            at(4, A, 550, 500),
            at(5, B, 1000, 300),
        ]),
        Key::Right,
        4,
    );
}

#[test]
fn other_monitor_uses_distance_instead_of_focus_history() {
    let mut state = paused([at(2, B, 1700, 300), at(3, B, 1100, 300)]);
    for id in [2, 1] {
        state.record_focus(Some(WindowId::new(id))).unwrap();
    }
    focus(state, Key::Right, 3);
}

#[test]
fn overlapping_floating_window_counts_but_equal_centres_do_not() {
    let mut floating = at(2, A, 401, 300);
    floating.model.set_user_float(true);
    focus(paused([floating]), Key::Right, 2);
    focus(paused([at(2, A, 400, 300)]), Key::Right, 1);
}

#[test]
fn only_visible_managed_windows_with_frames_can_receive_focus() {
    let candidate = || at(2, A, 600, 300);
    let mut minimized = candidate();
    minimized.observed.minimized = Observed::Known(true);
    let mut hidden = candidate();
    hidden.observed.off_space = Observed::Known(true);
    let mut own = candidate();
    own.observed.own_process = Observed::Known(true);
    let mut other = window_on(2, A, WorkspaceId::new(1));
    other.observed.frame = candidate().observed.frame;
    for w in [
        minimized,
        hidden,
        own,
        other,
        window_on(2, A, WorkspaceId::new(0)),
    ] {
        focus(paused([w]), Key::Right, 1);
    }
}

#[test]
fn other_monitor_does_not_fall_back_to_a_frameless_window() {
    focus(
        paused([window_on(2, B, WorkspaceId::new(0))]),
        Key::Right,
        1,
    );
}

#[test]
fn enabled_tiling_uses_the_layout_even_when_observed_order_is_reversed() {
    let mut state = paused([at(2, A, 100, 300)]);
    state.update_policy(|p| p.tiling_enabled = true);
    focus(state, Key::Right, 2);
}

#[test]
fn swap_without_another_monitor_leaves_the_session_untouched() {
    use crate::native_commands::commands_support::assert_atomic;
    use tessera_core::commands::CoreError;

    let mut state = paused([at(2, A, 600, 300)]);
    assert_atomic(
        &mut state,
        Command::SwapCardinal(Key::Right),
        CoreError::NoWindowInDirection(Key::Right.into()),
    );
}

#[test]
fn swap_crosses_to_the_next_monitor_without_exchanging_frames() {
    let mut state = paused([at(2, A, 600, 300), at(3, B, 1200, 300)]);
    let effects =
        tessera_core::commands::apply_command(&mut state, Command::SwapCardinal(Key::Right))
            .unwrap()
            .effects;
    let window = WindowId::new(1);
    assert_eq!(state.active_window(), Some(window));
    assert_eq!(state.window(window).unwrap().output(), B);
    assert_eq!(state.window(WindowId::new(2)).unwrap().output(), A);
    assert_eq!(
        effects,
        [Effect::MoveWindowToOutput {
            window,
            output: B,
            operation: super::commands_support::move_operation(&effects, window),
        }]
    );
}

#[test]
fn paused_focus_reaches_an_empty_monitor() {
    let mut state = paused([]);
    state.set_work_area(B, Rect::new(1000, 0, 1000, 800).unwrap());
    let effects =
        tessera_core::commands::apply_command(&mut state, Command::FocusCardinal(Key::Right))
            .unwrap()
            .effects;
    assert_eq!(effects, [Effect::FocusOutput { output: B }]);
}

#[test]
fn paused_focus_skips_a_monitor_with_only_our_own_window() {
    let mut own = at(2, B, 1100, 300);
    own.observed.own_process = Observed::Known(true);
    focus(paused([own]), Key::Right, 1);
}

#[test]
fn a_direction_starts_at_the_selected_monitor_when_its_windows_are_all_minimized() {
    const C: OutputId = OutputId::new(9);
    let press = |state: &mut Session, key| {
        tessera_core::commands::apply_command(state, Command::FocusCardinal(key))
            .unwrap()
            .effects
    };
    for (key, id) in [(Key::Right, 3), (Key::Left, 1)] {
        let mut minimized = at(2, B, 1100, 300);
        minimized.observed.minimized = Observed::Known(true);
        let mut state = paused([minimized, at(3, C, 2100, 300)]);
        state.set_work_area(C, Rect::new(2000, 0, 1000, 800).unwrap());

        assert_eq!(
            press(&mut state, Key::Right),
            [Effect::FocusOutput { output: B }]
        );
        assert_eq!(state.focused_output(), Some(B));

        let window = WindowId::new(id);
        assert_eq!(press(&mut state, key), [Effect::FocusWindow { window }]);
        assert_ne!(state.focused_output(), Some(B));
    }
}

#[test]
fn next_monitor_wraps_across_three_empty_monitors() {
    use tessera_core::commands::{ScreenTarget, apply_command};

    let mut state = Session::default();
    let [first, second, third] = [1, 2, 3].map(OutputId::new);
    for (output, x) in [(first, 0), (second, 1000), (third, 2000)] {
        state.set_work_area(output, Rect::new(x, 0, 1000, 800).unwrap());
    }
    // With no active window, a direction key establishes the initial choice.
    apply_command(&mut state, Command::FocusCardinal(Key::Right)).unwrap();
    assert_eq!(state.focused_output(), Some(first));
    for output in [second, third, first] {
        let outcome = apply_command(&mut state, Command::FocusScreen(ScreenTarget::Next)).unwrap();
        assert_eq!(outcome.effects, [Effect::FocusOutput { output }]);
        assert_eq!(state.focused_output(), Some(output));
        assert_eq!(state.active_window(), None);
    }
}

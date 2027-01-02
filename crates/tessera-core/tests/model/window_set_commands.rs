// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-window `set` commands: they take an explicit window and an explicit
//! value instead of acting on the focused window or toggling.

use crate::model::commands_support::{assert_atomic, assert_no_write};

use tessera_core::commands::{Command, CoreError, Effect, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session, WorkspaceId};

use crate::model::windows::window;

const A: OutputId = OutputId::new(0);

/// One output, three workspaces, windows 1..=3 on workspace 0, window 1 focused.
fn state() -> Session {
    let mut state = Session::default();
    state.set_work_area(A, Rect::new(0, 0, 1000, 800).unwrap());
    crate::model::commands_support::set_workspaces(&mut state, 3);
    state.windows = [window(1), window(2), window(3)]
        .into_iter()
        .map(|w| (w.id(), w))
        .collect();
    state
        .record_focus(Some(WindowId::new(1)))
        .expect("focus a known window");
    state
}

const W2: WindowId = WindowId::new(2);
const UNKNOWN: WindowId = WindowId::new(99);

#[test]
fn focus_window_emits_focus_effect_for_a_known_window() {
    let mut state = state();
    let effects = apply_command(&mut state, Command::FocusWindow(W2))
        .unwrap()
        .effects;
    assert_eq!(effects, vec![Effect::FocusWindow { window: W2 }]);
    crate::model::commands_support::confirm_intents(&mut state);
    assert_eq!(state.active_window(), Some(W2));
}

#[test]
fn focus_window_requests_focus_even_when_already_focused() {
    // `SetActiveWindow` mirrors an observed change and is a no-op here; an
    // agent's request must still reach the backend, which confirms it.
    let mut state = state();
    let focused = WindowId::new(1);
    let effects = apply_command(&mut state, Command::FocusWindow(focused))
        .unwrap()
        .effects;
    assert_eq!(effects, vec![Effect::FocusWindow { window: focused }]);
}

#[test]
fn focus_window_unknown_window_is_unknown_window_error() {
    assert_eq!(
        apply_command(&mut state(), Command::FocusWindow(UNKNOWN)),
        Err(CoreError::UnknownWindow(UNKNOWN))
    );
}

#[test]
fn set_window_floating_is_idempotent() {
    let mut state = state();
    assert_no_write(
        &mut state,
        Command::SetWindowFloating {
            window: W2,
            floating: false,
        },
        Vec::<Effect>::new(),
    );

    let effects = apply_command(
        &mut state,
        Command::SetWindowFloating {
            window: W2,
            floating: true,
        },
    )
    .unwrap()
    .effects;
    assert_ne!(effects, Vec::<Effect>::new(), "the flip retiles");
    assert!(state.window(W2).unwrap().is_floating());

    let again = apply_command(
        &mut state,
        Command::SetWindowFloating {
            window: W2,
            floating: true,
        },
    )
    .unwrap()
    .effects;
    assert_eq!(again, Vec::<Effect>::new());
}

#[test]
fn set_window_floating_matches_toggle_float_on_the_focused_window() {
    let mut toggled = state();
    let mut set = state();
    let expected = apply_command(&mut toggled, Command::ToggleFloat)
        .unwrap()
        .effects;
    let effects = apply_command(
        &mut set,
        Command::SetWindowFloating {
            window: WindowId::new(1),
            floating: true,
        },
    )
    .unwrap()
    .effects;
    assert_eq!(effects, expected);
    assert_eq!(set, toggled);
}

#[test]
fn set_window_sticky_matches_toggle_sticky_effects() {
    let mut toggled = state();
    let mut set = state();
    let expected = apply_command(&mut toggled, Command::ToggleSticky)
        .unwrap()
        .effects;
    let effects = apply_command(
        &mut set,
        Command::SetWindowSticky {
            window: WindowId::new(1),
            sticky: true,
        },
    )
    .unwrap()
    .effects;
    assert_eq!(effects, expected);
    assert_eq!(set, toggled);
}

#[test]
fn set_window_sticky_acts_on_a_window_that_is_not_focused_and_is_idempotent() {
    let mut state = state();
    let effects = apply_command(
        &mut state,
        Command::SetWindowSticky {
            window: W2,
            sticky: true,
        },
    )
    .unwrap()
    .effects;
    assert_eq!(
        effects,
        vec![Effect::SetWindowSticky {
            window: W2,
            sticky: true
        }]
    );
    crate::model::commands_support::confirm_intents(&mut state);
    assert!(state.window(W2).unwrap().is_sticky());
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
    assert_eq!(
        apply_command(
            &mut state,
            Command::SetWindowSticky {
                window: W2,
                sticky: true
            }
        )
        .unwrap()
        .effects,
        Vec::<Effect>::new()
    );
}

#[test]
fn move_window_to_workspace_emits_set_window_workspace_effect() {
    let mut state = state();
    let effects = apply_command(
        &mut state,
        Command::MoveWindowToWorkspace {
            window: W2,
            workspace: WorkspaceId::new(2),
        },
    )
    .unwrap()
    .effects;
    assert_eq!(
        effects[0],
        Effect::SetWindowWorkspace {
            window: W2,
            workspace: WorkspaceId::new(2),
            operation: crate::model::commands_support::move_operation(&effects, W2),
        }
    );
    crate::model::commands_support::confirm_intents(&mut state);
    assert_eq!(
        state.window(W2).unwrap().observed.membership,
        tessera_core::observed::WindowMembership::One(WorkspaceId::new(2))
    );
}

#[test]
fn move_window_to_workspace_to_its_own_workspace_is_a_noop() {
    let mut state = state();
    assert_eq!(
        apply_command(
            &mut state,
            Command::MoveWindowToWorkspace {
                window: W2,
                workspace: WorkspaceId::new(0)
            },
        )
        .unwrap()
        .effects,
        Vec::<Effect>::new()
    );
}

#[test]
fn move_window_to_workspace_rejects_invalid_workspace_and_unknown_window() {
    let mut state = state();
    assert_eq!(
        apply_command(
            &mut state,
            Command::MoveWindowToWorkspace {
                window: W2,
                workspace: WorkspaceId::new(3)
            },
        ),
        Err(CoreError::InvalidWorkspace(3))
    );
    assert_eq!(
        apply_command(
            &mut state,
            Command::MoveWindowToWorkspace {
                window: UNKNOWN,
                workspace: WorkspaceId::new(1)
            },
        ),
        Err(CoreError::UnknownWindow(UNKNOWN))
    );
    state.workspaces.clear();
    state.count_known = false;
    assert_eq!(
        apply_command(
            &mut state,
            Command::MoveWindowToWorkspace {
                window: W2,
                workspace: WorkspaceId::new(1)
            },
        ),
        Err(CoreError::WorkspaceTopologyUnavailable)
    );
}

#[test]
fn new_commands_do_not_commit_on_error() {
    for (command, expected) in [
        (
            Command::FocusWindow(UNKNOWN),
            CoreError::UnknownWindow(UNKNOWN),
        ),
        (
            Command::SetWindowFloating {
                window: UNKNOWN,
                floating: true,
            },
            CoreError::UnknownWindow(UNKNOWN),
        ),
        (
            Command::SetWindowSticky {
                window: UNKNOWN,
                sticky: true,
            },
            CoreError::UnknownWindow(UNKNOWN),
        ),
        (
            Command::MoveWindowToWorkspace {
                window: UNKNOWN,
                workspace: WorkspaceId::new(1),
            },
            CoreError::UnknownWindow(UNKNOWN),
        ),
        (
            Command::MoveWindowToWorkspace {
                window: W2,
                workspace: WorkspaceId::new(9),
            },
            CoreError::InvalidWorkspace(9),
        ),
    ] {
        assert_atomic(&mut state(), command, expected);
    }
}

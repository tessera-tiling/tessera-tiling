// SPDX-License-Identifier: GPL-3.0-or-later
//! Screen focus and throw-to-screen/workspace commands.

use crate::native_commands::commands_support::apply_and_confirm as apply_command;
use crate::native_commands::commands_support::{A, B, placements, state};
use tessera_core::commands::{Command, CoreError, Effect, ScreenTarget, WorkspaceTarget};
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, Session, TilingScope, WorkspaceId};

#[test]
fn focus_screen_by_index_and_output_agree() {
    let mut by_index = state();
    let mut by_output = state();
    apply_command(&mut by_index, Command::FocusScreen(ScreenTarget::Index(1))).unwrap();
    apply_command(
        &mut by_output,
        Command::FocusScreen(ScreenTarget::Output(B)),
    )
    .unwrap();
    assert_eq!(by_index.active_window(), Some(WindowId::new(4)));
    assert_eq!(by_index.active_window(), by_output.active_window());
}

#[test]
fn focus_screen_errors_are_typed_and_atomic() {
    let mut state = state();
    let before = state.clone();
    assert_eq!(
        apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(9))),
        Err(CoreError::InvalidScreenIndex(9))
    );
    assert_eq!(
        apply_command(
            &mut state,
            Command::FocusScreen(ScreenTarget::Output(OutputId::new(7)))
        ),
        Err(CoreError::UnknownOutput(OutputId::new(7)))
    );
    assert_eq!(state, before);

    let mut empty = Session::default();
    assert_eq!(
        apply_command(&mut empty, Command::FocusScreen(ScreenTarget::Index(0))),
        Err(CoreError::NoOutputs)
    );
}

#[test]
fn focus_screen_on_an_empty_output_emits_focus_output() {
    let mut state = state();
    state.windows.retain(|_, window| window.output() == A);
    assert_eq!(
        apply_command(&mut state, Command::FocusScreen(ScreenTarget::Index(1))).unwrap(),
        vec![Effect::FocusOutput { output: B }]
    );
    assert_eq!(state.active_window(), None);
    assert_eq!(state.focused_output(), Some(B));
}

#[test]
fn throw_screen_by_index_moves_the_focused_window_to_the_back_of_the_target() {
    let mut state = state();
    let effects = apply_command(&mut state, Command::ThrowScreen(ScreenTarget::Index(1))).unwrap();
    assert_eq!(
        effects[0],
        Effect::MoveWindowToOutput {
            window: WindowId::new(1),
            output: B,
            operation: super::commands_support::move_operation(&effects, WindowId::new(1)),
        }
    );
    assert_eq!(state.window(WindowId::new(1)).unwrap().output(), B);
    assert_eq!(
        placements(&state, B),
        vec![WindowId::new(4), WindowId::new(1)]
    );
    assert_eq!(
        placements(&state, A),
        vec![WindowId::new(2), WindowId::new(3)]
    );
    assert_eq!(state.active_window(), Some(WindowId::new(1)));
}

#[test]
fn throw_screen_to_the_same_output_is_a_noop() {
    let mut state = state();
    let before = state.clone();
    assert_eq!(
        tessera_core::commands::apply_command(
            &mut state,
            Command::ThrowScreen(ScreenTarget::Index(0))
        )
        .unwrap()
        .effects,
        Vec::<Effect>::new()
    );
    assert_eq!(state, before);
}

#[test]
fn throw_screen_to_an_excluded_output_changes_nothing() {
    let mut state = state();
    state.update_policy(|policy| policy.scope = TilingScope::Output(A));
    let before = state.clone();
    assert_eq!(
        tessera_core::commands::apply_command(
            &mut state,
            Command::ThrowScreen(ScreenTarget::Output(B))
        )
        .unwrap()
        .effects,
        vec![Effect::LeaveUntouched { output: B }]
    );
    assert_eq!(state, before);
}

#[test]
fn throw_screen_respects_the_window_cap_on_the_target_output() {
    let mut state = state();
    state.update_policy(|policy| policy.window_max_count = 1);
    apply_command(&mut state, Command::ThrowScreen(ScreenTarget::Next)).unwrap();
    assert_eq!(placements(&state, B), vec![WindowId::new(4)]);
}

// --- Throw to workspace -----------------------------------------------------

#[test]
fn throw_workspace_by_index_moves_the_window_and_clears_focus() {
    let mut state = state();
    let effects = apply_command(
        &mut state,
        Command::ThrowWorkspace(WorkspaceTarget::Index(2)),
    )
    .unwrap();
    assert_eq!(
        effects[0],
        Effect::SetWindowWorkspace {
            window: WindowId::new(1),
            workspace: WorkspaceId::new(2),
            operation: super::commands_support::move_operation(&effects, WindowId::new(1)),
        }
    );
    assert_eq!(
        state.window(WindowId::new(1)).unwrap().observed.membership,
        tessera_core::observed::WindowMembership::One(WorkspaceId::new(2))
    );
    assert_eq!(
        placements(&state, A),
        vec![WindowId::new(2), WindowId::new(3)]
    );
    assert_eq!(state.active_window(), None);
    assert!(matches!(effects.last(), Some(Effect::ApplyFrames { .. })));
}

#[test]
fn throw_workspace_validates_topology_and_indices_atomically() {
    let mut state = state();
    let before = state.clone();
    assert_eq!(
        apply_command(
            &mut state,
            Command::ThrowWorkspace(WorkspaceTarget::Index(3))
        ),
        Err(CoreError::InvalidWorkspace(3))
    );
    assert_eq!(state, before);

    state.workspaces.clear();
    state.count_known = false;
    assert_eq!(
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)),
        Err(CoreError::WorkspaceTopologyUnavailable)
    );
}

#[test]
fn throw_workspace_relative_moves_do_not_wrap() {
    let mut state = state();
    assert_eq!(
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Left)).unwrap(),
        Vec::<Effect>::new()
    );
    state
        .window_mut(WindowId::new(1))
        .unwrap()
        .observed
        .membership = tessera_core::observed::WindowMembership::One(WorkspaceId::new(2));
    state.workspace = WorkspaceId::new(2);
    assert_eq!(
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap(),
        Vec::<Effect>::new()
    );
}

#[test]
fn throw_workspace_without_a_focused_window_fails() {
    let mut state = state();
    state.record_focus(None).expect("focus a known window");
    assert_eq!(
        apply_command(
            &mut state,
            Command::ThrowWorkspace(WorkspaceTarget::Index(1))
        ),
        Err(CoreError::NoActiveWindow)
    );
}

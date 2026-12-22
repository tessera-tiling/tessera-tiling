// SPDX-License-Identifier: GPL-3.0-or-later
//! Custom layout and main-pane command forwarding.

use crate::native_commands::commands_support::{A, B, state, unfocused_state};
use tessera_core::actions::{CustomCommand, MainPaneCommand};
use tessera_core::commands::{Command, CoreError, Effect, ForwardedCommand, apply_command};
use tessera_core::layout::WindowId;
use tessera_core::model::{TilingScope, WorkspaceId};

#[test]
fn custom_layout_commands_forward_to_the_active_output_and_workspace() {
    let mut state = state();
    state.workspace = WorkspaceId::new(2);
    state
        .window_mut(WindowId::new(4))
        .unwrap()
        .observed
        .membership = tessera_core::observed::WindowMembership::One(WorkspaceId::new(2));
    state
        .record_focus(Some(WindowId::new(4)))
        .expect("focus a known window");
    for number in 1..=4 {
        let command = format!("command{number}").parse::<CustomCommand>().unwrap();
        let effects = apply_command(&mut state, Command::CustomLayoutCommand(command))
            .unwrap()
            .effects;
        assert_eq!(
            effects,
            vec![Effect::ForwardToCustomLayout {
                command: command.into(),
                output: B,
                workspace: WorkspaceId::new(2),
            }]
        );
    }
}

#[test]
fn custom_layout_command_without_focus_reports_no_active_window() {
    let mut state = unfocused_state();
    assert_eq!(
        apply_command(
            &mut state,
            Command::CustomLayoutCommand(CustomCommand::Command1)
        ),
        Err(CoreError::NoActiveWindow)
    );
}

#[test]
fn custom_layout_command_uses_the_remembered_focused_output_when_unfocused() {
    let mut state = state();
    state.record_focus(None).expect("focus a known window");
    state.focus_choice = Some(B);
    assert_eq!(
        apply_command(
            &mut state,
            Command::CustomLayoutCommand(CustomCommand::Command2)
        )
        .unwrap()
        .effects,
        vec![Effect::ForwardToCustomLayout {
            command: CustomCommand::Command2.into(),
            output: B,
            workspace: WorkspaceId::new(0),
        }]
    );
}

#[test]
fn custom_layout_command_on_an_excluded_output_is_left_untouched() {
    let mut state = state();
    state.update_policy(|policy| policy.scope = TilingScope::Output(B));
    assert_eq!(
        apply_command(
            &mut state,
            Command::CustomLayoutCommand(CustomCommand::Command1)
        )
        .unwrap()
        .effects,
        vec![Effect::LeaveUntouched { output: A }]
    );
}

#[test]
fn main_pane_commands_also_delegate_to_the_active_custom_layout() {
    // The reducer is protocol-neutral: it offers the delegation on every
    // native main-pane command, and the adapter ignores it when no custom
    // layout owns the arrangement. The forwarded names match the reference
    // implementation's `commands` keys (`expandMain`, `shrinkMain`,
    // `increaseMain`, `decreaseMain`).
    let mut state = state();
    for (command, forwarded) in [
        (Command::ExpandMain, MainPaneCommand::ExpandMain),
        (Command::ShrinkMain, MainPaneCommand::ShrinkMain),
        (
            Command::IncreaseMainPaneCount,
            MainPaneCommand::IncreaseMain,
        ),
        (
            Command::DecreaseMainPaneCount,
            MainPaneCommand::DecreaseMain,
        ),
    ] {
        let effects = apply_command(&mut state, command).unwrap().effects;
        assert_eq!(
            effects.last(),
            Some(&Effect::ForwardToCustomLayout {
                command: ForwardedCommand::MainPane(forwarded),
                output: A,
                workspace: WorkspaceId::new(0),
            }),
            "{}",
            forwarded.as_ref()
        );
    }
    // The native ratio and count still changed, so built-in layouts keep the
    // exact same behavior.
    assert!((state.effective(None).options.main_pane_ratio - 0.5).abs() < 1e-9);
    assert_eq!(state.effective(None).options.main_pane_count, 1);
}

#[test]
fn main_pane_commands_outside_the_scope_do_not_delegate() {
    let mut state = state();
    // The focused window is on A, which is outside the scope.
    state.update_policy(|policy| policy.scope = TilingScope::Output(B));
    for command in [
        Command::ExpandMain,
        Command::ShrinkMain,
        Command::IncreaseMainPaneCount,
        Command::DecreaseMainPaneCount,
    ] {
        assert_eq!(
            apply_command(&mut state, command).unwrap().effects,
            vec![Effect::LeaveUntouched { output: A }]
        );
    }
}

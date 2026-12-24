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
fn custom_layout_command_before_any_focus_uses_the_primary_output() {
    let mut state = unfocused_state();
    let effects = apply_command(
        &mut state,
        Command::CustomLayoutCommand(CustomCommand::Command1),
    )
    .unwrap()
    .effects;
    assert!(
        matches!(
            effects[..],
            [Effect::ForwardToCustomLayout { output: A, .. }]
        ),
        "{effects:?}"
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

#[test]
fn pointer_target_agrees_with_scope_slot_and_forwarding() {
    use tessera_core::{
        ArrangementMode,
        layout::LayoutId,
        observed::{Observed, ObservedChange},
    };
    for command in [
        Command::ExpandMain,
        Command::IncreaseMainPaneCount,
        Command::EqualizeSplits,
        Command::SelectLayout(LayoutId::Wide),
    ] {
        let mut session = state();
        session.update_policy(|p| {
            p.arrangement = ArrangementMode::IndependentPerOutput;
            p.focus_follows_mouse = true;
            p.scope = TilingScope::Output(B);
        });
        session.record_focus(Some(WindowId::new(1))).unwrap();
        session.observe(ObservedChange::PointerOutput(Observed::Known(B)));
        session.slot_mut(Some(B)).options.main_pane_ratio = 0.6;
        let a = session.effective(Some(A));
        let b = session.effective(Some(B));
        let forwards = matches!(
            command,
            Command::ExpandMain | Command::IncreaseMainPaneCount
        );
        let effects = apply_command(&mut session, command).unwrap().effects;
        assert_eq!(session.effective(Some(A)), a);
        assert_ne!(session.effective(Some(B)), b);
        let outputs: Vec<_> = effects
            .iter()
            .filter_map(|effect| match effect {
                Effect::ForwardToCustomLayout { output, .. } => Some(*output),
                _ => None,
            })
            .collect();
        assert_eq!(outputs, if forwards { vec![B] } else { vec![] });
    }
}

#[test]
fn explicit_target_expands_only_b() {
    let mut session = state();
    session.update_policy(|p| p.arrangement = tessera_core::ArrangementMode::IndependentPerOutput);
    let a = session.effective(Some(A));
    let b = session.effective(Some(B));
    apply_command(
        &mut session,
        Command::OnOutput {
            output: B,
            command: Box::new(Command::ExpandMain),
        },
    )
    .unwrap();
    assert_eq!(session.effective(Some(A)), a);
    assert!(session.effective(Some(B)).options.main_pane_ratio > b.options.main_pane_ratio);
}

#[test]
fn a_named_monitor_cannot_redirect_a_session_command() {
    let mut session = state();
    let before = session.clone();
    let command = Command::OnOutput {
        output: B,
        command: Box::new(Command::ToggleTiling),
    };
    assert_eq!(
        apply_command(&mut session, command),
        Err(CoreError::Unhandled)
    );
    assert_eq!(session, before);
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Scope resolution of layout commands: slot, reach and target output.

use crate::model::commands_support::{state, unfocused_state};
use tessera_core::CoreError;
use tessera_core::commands::{Command, Effect, apply_command};
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{
    ArrangementMode, LayoutMemory, LayoutSlot, OutputId, ScopeReach, Session, TilingScope,
    WorkspaceId,
};
use tessera_core::observed::{Observed, ObservedChange, Unobserved};

const A: OutputId = OutputId::new(0);
const B: OutputId = OutputId::new(1);

fn independent() -> Session {
    let mut session = state();
    session.update_policy(|policy| {
        policy.arrangement = ArrangementMode::IndependentPerOutput;
        policy.layout_memory = LayoutMemory::PerWorkspace;
    });
    session
}

fn slot(output: Option<OutputId>) -> LayoutSlot {
    LayoutSlot {
        workspace: Some(WorkspaceId::new(0)),
        output,
    }
}

#[test]
fn resolve_scope_shared_needs_no_output_and_reaches_every_output_of_the_workspace() {
    let mut session = unfocused_state();
    session.update_policy(|policy| policy.layout_memory = LayoutMemory::PerWorkspace);
    let scope = session.resolve_scope(None).expect("shared needs no output");
    assert_eq!(scope.slot, slot(None));
    assert_eq!(scope.reach, ScopeReach::AllOutputsOfWorkspace);
}

#[test]
fn resolve_scope_global_memory_shared_reaches_everywhere() {
    let mut session = state();
    session.update_policy(|policy| policy.layout_memory = LayoutMemory::Global);
    let scope = session.resolve_scope(None).expect("shared resolves");
    assert_eq!(
        scope.slot,
        LayoutSlot {
            workspace: None,
            output: None
        }
    );
    assert_eq!(scope.reach, ScopeReach::Everywhere);
}

#[test]
fn resolve_scope_independent_takes_the_focused_output_and_reaches_this_slot() {
    let mut session = independent();
    session
        .record_focus(Some(WindowId::new(4)))
        .expect("focus B");
    let scope = session.resolve_scope(None).expect("focused output");
    assert_eq!(scope.slot, slot(Some(B)));
    assert_eq!(scope.reach, ScopeReach::ThisSlot);
}

#[test]
fn resolve_scope_hint_wins_over_the_focused_output() {
    let mut session = independent();
    session
        .record_focus(Some(WindowId::new(4)))
        .expect("focus B");
    let scope = session.resolve_scope(Some(A)).expect("hint");
    assert_eq!(scope.slot, slot(Some(A)));
}

#[test]
fn resolve_scope_independent_without_any_output_is_an_error() {
    let mut session = unfocused_state();
    session.update_policy(|policy| {
        policy.arrangement = ArrangementMode::IndependentPerOutput;
        policy.layout_memory = LayoutMemory::PerWorkspace;
    });
    assert_eq!(session.resolve_scope(None), Err(CoreError::NoActiveWindow));
}

#[test]
fn resolve_scope_global_independent_reaches_every_workspace_of_the_output() {
    let mut session = independent();
    session.update_policy(|policy| policy.layout_memory = LayoutMemory::Global);
    let scope = session.resolve_scope(Some(B)).expect("hint");
    assert_eq!(
        scope.slot,
        LayoutSlot {
            workspace: None,
            output: Some(B)
        }
    );
    assert_eq!(scope.reach, ScopeReach::AllWorkspacesOfOutput);
}

#[test]
fn resolve_scope_ensure_slot_keeps_the_slot_it_finds() {
    let mut session = independent();
    let scope = session.resolve_scope(Some(B)).expect("hint");
    session.ensure_slot(&scope).layout = tessera_core::layout::LayoutId::Wide;
    session.ensure_slot(&scope);
    let layouts = session
        .workspace_layout(WorkspaceId::new(0))
        .expect("slot exists");
    assert_eq!(
        layouts.per_output[&B].layout,
        tessera_core::layout::LayoutId::Wide
    );
}

#[test]
fn target_output_pointer_policy_acts_on_the_pointer_output() {
    let mut session = independent();
    session.update_policy(|policy| policy.focus_follows_mouse = true);
    session
        .record_focus(Some(WindowId::new(1)))
        .expect("focus A");
    session.observe(ObservedChange::PointerOutput(Observed::Known(B)));
    let scope = session.resolve_scope(None).expect("pointer output");
    assert_eq!(scope.slot, slot(Some(B)));
}

#[test]
fn target_output_unknown_pointer_falls_back_to_the_focused_output() {
    let mut session = independent();
    session.update_policy(|policy| policy.focus_follows_mouse = true);
    session
        .record_focus(Some(WindowId::new(1)))
        .expect("focus A");
    session.observe(ObservedChange::PointerOutput(Observed::Unknown(
        Unobserved::Unread,
    )));
    let scope = session.resolve_scope(None).expect("focused output");
    assert_eq!(scope.slot, slot(Some(A)));
}

#[test]
fn target_output_focused_window_policy_ignores_the_pointer() {
    let mut session = independent();
    session
        .record_focus(Some(WindowId::new(1)))
        .expect("focus A");
    session.observe(ObservedChange::PointerOutput(Observed::Known(B)));
    let scope = session.resolve_scope(None).expect("focused output");
    assert_eq!(scope.slot, slot(Some(A)));
}

#[test]
fn a_connected_output_has_its_slot_seeded_from_the_shared_layout() {
    let mut session = independent();
    session.set_output_layout(A, tessera_core::layout::LayoutId::Wide);
    let late = OutputId::new(7);
    session.set_work_area(
        late,
        tessera_core::geometry::Rect::new(2000, 0, 1000, 800).unwrap(),
    );
    assert_eq!(session.output_layout(late), Some(session.shared_layout()),);
}

#[test]
fn a_lookup_for_an_absent_slot_returns_none() {
    let session = independent();
    let absent = OutputId::new(9);
    assert_eq!(session.output_layout(absent), None);
    assert_eq!(session.layout_choice(Some(absent)), None);
}

/// The commands that can name the output they change.
fn on(output: OutputId) -> impl Iterator<Item = Command> {
    [
        Command::SelectLayout(LayoutId::Wide),
        Command::ToggleLayout(LayoutId::Wide),
        Command::CycleLayout { forward: true },
        Command::SetMainPaneRatio(0.7),
        Command::SetMainPaneCount(2),
        Command::ExpandMain,
        Command::ShrinkMain,
    ]
    .into_iter()
    .map(move |command| Command::OnOutput {
        output,
        command: Box::new(command),
    })
}

/// The focus is on A, inside the scope or not: neither matters to a command that names B.
#[test]
fn a_command_that_names_an_output_changes_only_that_one() {
    for scope in [TilingScope::AllOutputs, TilingScope::Output(B)] {
        for command in on(B) {
            let mut session = independent();
            session.update_policy(|policy| policy.scope = scope);
            let before = session.clone();
            let effects = apply_command(&mut session, command.clone()).expect("B is connected");
            assert_ne!(
                session.output_layout(B),
                before.output_layout(B),
                "{command:?}"
            );
            assert_eq!(
                session.output_layout(A),
                before.output_layout(A),
                "{command:?}"
            );
            for effect in effects {
                match effect {
                    Effect::ApplyFrames { output, .. }
                    | Effect::ForwardToCustomLayout { output, .. } => {
                        assert_eq!(output, B, "{command:?}");
                    }
                    Effect::ShowLayoutHud => {}
                    other => panic!("{command:?}: {other:?}"),
                }
            }
        }
    }
}

#[test]
fn a_command_that_names_an_output_outside_the_scope_leaves_it_alone() {
    for command in on(B) {
        let mut session = independent();
        session.update_policy(|policy| policy.scope = TilingScope::Output(A));
        let before = session.clone();
        assert_eq!(
            apply_command(&mut session, command.clone()),
            Ok(vec![Effect::LeaveUntouched { output: B }]),
            "{command:?}"
        );
        assert_eq!(session, before, "{command:?}");
    }
}

#[test]
fn a_command_that_names_an_absent_output_is_refused() {
    let absent = OutputId::new(9);
    for command in on(absent) {
        let mut session = independent();
        let before = session.clone();
        assert_eq!(
            apply_command(&mut session, command.clone()),
            Err(CoreError::UnknownOutput(absent)),
            "{command:?}"
        );
        assert_eq!(session, before, "{command:?}");
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Scope resolution of layout commands: slot, reach and target output.

use crate::model::commands_support::{state, unfocused_state};
use tessera_core::CoreError;
use tessera_core::commands::{Command, Effect, apply_command};
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{
    ArrangementMode, LayoutMemory, OutputId, Session, TilingScope, WorkspaceId,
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

fn slot(output: Option<OutputId>) -> (Option<WorkspaceId>, Option<OutputId>) {
    (Some(WorkspaceId::new(0)), output)
}

#[test]
fn resolve_scope_shared_needs_no_output_and_reaches_every_output_of_the_workspace() {
    let mut session = unfocused_state();
    session.update_policy(|policy| policy.layout_memory = LayoutMemory::PerWorkspace);
    let scope = session.resolve_scope(None).expect("shared needs no output");
    assert_eq!((scope.slot.workspace, scope.slot.output), slot(None));
}

#[test]
fn resolve_scope_global_memory_shared_reaches_everywhere() {
    let mut session = state();
    session.update_policy(|policy| policy.layout_memory = LayoutMemory::Global);
    let scope = session.resolve_scope(None).expect("shared resolves");
    assert_eq!((scope.slot.workspace, scope.slot.output), (None, None));
}

#[test]
fn resolve_scope_independent_takes_the_focused_output_and_reaches_this_slot() {
    let mut session = independent();
    session
        .record_focus(Some(WindowId::new(4)))
        .expect("focus B");
    let scope = session.resolve_scope(None).expect("focused output");
    assert_eq!((scope.slot.workspace, scope.slot.output), slot(Some(B)));
}

#[test]
fn resolve_scope_hint_wins_over_the_focused_output() {
    let mut session = independent();
    session
        .record_focus(Some(WindowId::new(4)))
        .expect("focus B");
    let scope = session.resolve_scope(Some(A)).expect("hint");
    assert_eq!((scope.slot.workspace, scope.slot.output), slot(Some(A)));
}

#[test]
fn resolve_scope_independent_without_any_output_is_an_error() {
    let mut session = Session::default();
    session.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
    assert_eq!(session.resolve_scope(None), Err(CoreError::NoActiveWindow));
}

#[test]
fn a_layout_command_before_any_focus_acts_on_the_primary_output_or_on_all() {
    for (arrangement, output, reaches_b) in [
        (ArrangementMode::Shared, None, true),
        (ArrangementMode::IndependentPerOutput, Some(A), false),
    ] {
        let mut session = unfocused_state();
        session.update_policy(|policy| policy.arrangement = arrangement);
        let other = session.effective(Some(B)).layout();
        assert_eq!(session.command_output(), output, "{arrangement:?}");

        apply_command(&mut session, Command::SelectLayout(LayoutId::Wide)).unwrap();

        assert_eq!(session.effective(Some(A)).layout(), LayoutId::Wide);
        let expected = if reaches_b { LayoutId::Wide } else { other };
        assert_eq!(session.effective(Some(B)).layout(), expected);
    }
}

#[test]
fn resolve_scope_global_independent_reaches_every_workspace_of_the_output() {
    let mut session = independent();
    session.update_policy(|policy| policy.layout_memory = LayoutMemory::Global);
    let scope = session.resolve_scope(Some(B)).expect("hint");
    assert_eq!((scope.slot.workspace, scope.slot.output), (None, Some(B)));
}

#[test]
fn resolve_scope_ensure_slot_keeps_the_slot_it_finds() {
    let mut session = independent();
    let scope = session.resolve_scope(Some(B)).expect("hint");
    session
        .slot_mut(scope.slot.output)
        .pick(tessera_core::layout::LayoutId::Wide);
    session.slot_mut(scope.slot.output);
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
    assert_eq!((scope.slot.workspace, scope.slot.output), slot(Some(B)));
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
    assert_eq!((scope.slot.workspace, scope.slot.output), slot(Some(A)));
}

#[test]
fn target_output_focused_window_policy_ignores_the_pointer() {
    let mut session = independent();
    session
        .record_focus(Some(WindowId::new(1)))
        .expect("focus A");
    session.observe(ObservedChange::PointerOutput(Observed::Known(B)));
    let scope = session.resolve_scope(None).expect("focused output");
    assert_eq!((scope.slot.workspace, scope.slot.output), slot(Some(A)));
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
    assert_eq!(
        session.layouts()[&session.layout_slot(Some(late))],
        session.effective(None)
    );
}

#[test]
fn a_missing_slot_inherits_the_shared_choice_without_creating_an_entry() {
    let mut session = independent();
    session
        .slot_mut(None)
        .pick(tessera_core::layout::LayoutId::Grid);
    let absent = OutputId::new(9);
    assert_eq!(session.effective(Some(absent)), session.effective(None));
    assert_eq!(session.layout_choice(Some(absent)), None);
}

#[test]
fn layout_reader_matrix() {
    for memory in [LayoutMemory::Global, LayoutMemory::PerWorkspace] {
        for arrangement in [
            ArrangementMode::Shared,
            ArrangementMode::IndependentPerOutput,
        ] {
            for present in [false, true] {
                let mut session = Session::default();
                session.update_policy(|p| {
                    p.layout_memory = memory;
                    p.arrangement = arrangement;
                });
                session.slot_mut(Some(A)).pick(LayoutId::Wide);
                if present {
                    session.set_output_layout(B, LayoutId::Grid);
                }
                let scope = session.resolve_scope(Some(B)).unwrap();
                let shared = arrangement == ArrangementMode::Shared;
                let expected = if present {
                    LayoutId::Grid
                } else if shared {
                    LayoutId::Wide
                } else {
                    LayoutId::Tall
                };
                assert_eq!(session.effective(scope.slot.output).layout(), expected);
                assert_eq!(session.effective(Some(B)).layout(), expected);
                assert_eq!(
                    session.effective(None).layout(),
                    if shared { expected } else { LayoutId::Tall }
                );
                assert_eq!(
                    session.effective(session.command_output()),
                    session.effective(None)
                );
                assert_eq!(
                    session.effective(Some(B)).options.main_pane_ratio,
                    session.effective(None).options.main_pane_ratio
                );
            }
        }
    }
}

#[test]
fn restore_one_monitor_never_writes_an_invisible_choice() {
    use tessera_core::model::SlotLayout;
    let mut session = Session::default();
    let before = session.clone();
    let result = apply_command(
        &mut session,
        Command::RestoreSlot {
            workspace: Some(WorkspaceId::new(0)),
            output: Some(B),
            entry: SlotLayout::new(LayoutId::Wide, None, Default::default()),
        },
    );
    if result.is_err() {
        assert_eq!(session, before);
    } else {
        assert_eq!(session.effective(Some(B)).layout(), LayoutId::Wide);
    }
}

#[test]
fn a_shared_layout_refuses_monitor_edits_without_reporting_a_connected_monitor_missing() {
    let mut session = state();
    let before = session.clone();
    for (output, expected) in [
        (B, CoreError::Unhandled),
        (OutputId::new(9), CoreError::UnknownOutput(OutputId::new(9))),
    ] {
        let workspace = session.workspace;
        for command in [
            Command::SetWorkspaceOutputLayout {
                workspace,
                output,
                layout: LayoutId::Wide,
            },
            Command::RestoreSlot {
                workspace: Some(workspace),
                output: Some(output),
                entry: Default::default(),
            },
            Command::RestoreSlotOptions {
                workspace: Some(workspace),
                output: Some(output),
                options: Default::default(),
            },
        ] {
            assert_eq!(apply_command(&mut session, command).unwrap_err(), expected);
            assert_eq!(session, before);
        }
    }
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
                session.effective(Some(B)),
                before.effective(Some(B)),
                "{command:?}"
            );
            assert_eq!(
                session.effective(Some(A)),
                before.effective(Some(A)),
                "{command:?}"
            );
            for effect in effects.effects {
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
            apply_command(&mut session, command.clone()).map(|applied| applied.effects),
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

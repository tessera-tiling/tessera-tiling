// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_workspace_switch_keeps_the_arrangement_of_an_output_without_workspaces() {
    let mut session = Session::default();
    for command in [
        Command::SetLayoutMemory(LayoutMemory::PerWorkspace),
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ] {
        apply_command(&mut session, command).unwrap();
    }
    session.observe(beside_an_output_without_workspaces(0));
    session.observe(beside_an_output_without_workspaces(1));
    session.observe(beside_an_output_without_workspaces(0));
    let output = OutputId::new(2);
    let choose = |session: &mut Session, workspace, layout, rank: [u64; 2]| {
        let workspace = WorkspaceId::new(workspace);
        apply_command(
            session,
            Command::SetWorkspaceOutputLayout {
                workspace,
                output,
                layout,
            },
        )
        .unwrap();
        let area = session.area_key(workspace, output);
        session.areas.get_mut(&area).unwrap().rank = rank.map(WindowId::new).to_vec();
    };
    let shown = |session: &Session| {
        let slot = session.layout_slot(Some(output));
        (
            session.tiled_window_ids(output),
            session.layouts()[&slot].layout(),
        )
    };

    choose(&mut session, 0, LayoutId::Wide, [4, 3]);
    let before = shown(&session);
    assert_eq!(before.0, [4, 3].map(WindowId::new));
    session.observe(beside_an_output_without_workspaces(1));
    assert_eq!(shown(&session), before, "the switch moved windows");
    assert!(session.tiled_window_ids(OutputId::new(1)).is_empty());

    choose(&mut session, 1, LayoutId::Tall, [3, 4]);
    let after = shown(&session);
    assert_ne!(after, before);
    session.observe(beside_an_output_without_workspaces(0));
    assert_eq!(shown(&session), after, "the way back moved windows");
    assert_eq!(
        session.tiled_window_ids(OutputId::new(1)),
        [1, 2].map(WindowId::new)
    );
}

/// The desktop keeps a window of such an output on every workspace: a request to send it to one is
/// refused before anything changes, and a window beside it still goes.
#[test]
fn a_window_of_an_output_without_workspaces_is_not_sent_to_one() {
    let mut session = session_with(LayoutMemory::PerWorkspace, ArrangementMode::Shared);
    session.observe(on_three_workspaces(0, true));
    session.record_focus(Some(WindowId::new(3))).unwrap();
    let before = session.clone();
    let to = |window| Command::MoveWindowToWorkspace {
        window: WindowId::new(window),
        workspace: WorkspaceId::new(1),
    };
    for command in [
        Command::ThrowWorkspace(WorkspaceTarget::Index(1)),
        Command::ThrowWorkspace(WorkspaceTarget::Right),
        to(3),
    ] {
        assert_eq!(
            apply_command(&mut session, command).map(|_| ()),
            Err(CoreError::OutputWithoutWorkspaces(OutputId::new(2)))
        );
        assert_eq!(session, before);
    }
    apply_command(&mut session, to(1)).unwrap();
}

/// A saved session names no workspace for a window of such an output, and one that names a workspace
/// there reports it and still restores the rest.
#[test]
fn a_saved_session_sends_no_window_to_a_workspace_of_an_output_without_them() {
    use tessera_core::saved_session::{
        PlacementStep, RestoreOutcome, SavedSession, SessionName, SlotPlacement,
        WorkspacePlacement, plan_entry,
    };
    let mut session = session_with(LayoutMemory::PerWorkspace, ArrangementMode::Shared);
    session.observe(beside_an_output_without_workspaces(0));
    let name = SessionName::new("work").unwrap();
    let entries = SavedSession::capture(&session, name, 0, true, None).entries;
    let named: Vec<_> = entries
        .iter()
        .map(|entry| entry.workspace.is_some())
        .collect();
    assert_eq!(named, [true, true, false, false]);

    let mut saved = entries[2].clone();
    saved.workspace = Some(WorkspacePlacement {
        index: 1,
        name: "2".into(),
    });
    saved.slot = SlotPlacement::Tiled { order: 0 };
    let plan = |window| {
        let window = session.window(WindowId::new(window)).unwrap();
        plan_entry(&saved, window, &session, true)
    };
    assert_eq!(
        plan(1).steps,
        [
            PlacementStep::MoveToOutput(OutputId::new(2)),
            PlacementStep::SlotOrder(0),
        ]
    );
    assert!(plan(3).steps.is_empty());
    for window in [1, 3] {
        assert_eq!(plan(window).outcome, RestoreOutcome::WorkspaceUnsupported);
    }
}

/// The session was saved while the output had no workspaces. Afterwards it has them, or it is gone:
/// a window without a saved workspace stays in the one it opened in, and that is no fault to
/// report. An entry that names a workspace still sends its window there.
#[test]
fn a_saved_session_without_a_workspace_is_restored_where_the_output_has_them_or_is_gone() {
    use tessera_core::saved_session::{
        PlacementStep, RestoreOutcome, SavedSession, SessionName, WorkspacePlacement, plan_entry,
    };
    let mut session = session_with(LayoutMemory::PerWorkspace, ArrangementMode::Shared);
    session.observe(beside_an_output_without_workspaces(1));
    let name = SessionName::new("work").unwrap();
    let mut entries = SavedSession::capture(&session, name, 0, true, None).entries;
    let mut saved = entries.remove(2);
    assert_eq!(saved.workspace, None);
    let ObservedChange::Rebuild(mut now) = beside_an_output_without_workspaces(1) else {
        unreachable!()
    };
    now.outputs_on_every_workspace.clear();
    session.observe(ObservedChange::Rebuild(now.clone()));
    let window = |session: &Session, id| session.window(WindowId::new(id)).unwrap().clone();
    let plan = plan_entry(&saved, &window(&session, 3), &session, true);
    assert_eq!(
        (plan.steps, plan.outcome),
        (vec![], RestoreOutcome::AlreadyPlaced)
    );

    saved.workspace = Some(WorkspacePlacement {
        index: 0,
        name: "1".into(),
    });
    let plan = plan_entry(&saved, &window(&session, 3), &session, true);
    assert_eq!(
        plan.steps[0],
        PlacementStep::MoveToWorkspace(WorkspaceId::new(0))
    );
    assert_eq!(plan.outcome, RestoreOutcome::Placed);

    saved.workspace = None;
    now.outputs.truncate(1);
    now.windows = vec![sample_window(
        3,
        1,
        WindowMembership::One(WorkspaceId::new(1)),
    )];
    session.observe(ObservedChange::Rebuild(now));
    let plan = plan_entry(&saved, &window(&session, 3), &session, true);
    assert_eq!(plan.steps, vec![]);
    assert_eq!(
        plan.outcome,
        RestoreOutcome::OutputMissing {
            fallback: Some(OutputKey::new("DP-1")),
        }
    );
}

/// Docking makes another monitor the primary one, and the preference of the desktop can change: an
/// output starts and stops to show the same windows on every workspace. What the other workspaces
/// had there is still there afterwards.
#[test]
fn an_output_that_loses_its_workspaces_for_a_while_gets_every_arrangement_back() {
    for memory in [LayoutMemory::PerWorkspace, LayoutMemory::Global] {
        for arrangement in [
            ArrangementMode::IndependentPerOutput,
            ArrangementMode::Shared,
        ] {
            loses_its_workspaces_for_a_while(memory, arrangement);
        }
    }
}

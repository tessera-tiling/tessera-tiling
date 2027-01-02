// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The desktop does not move a window of such an output to a workspace, so its tile stays.
#[test]
fn a_window_without_workspaces_sent_to_one_keeps_its_place() {
    let mut session = Session::default();
    session.observe(beside_an_output_without_workspaces(0));
    let output = OutputId::new(2);
    let before = session.tiled_window_ids(output);
    session
        .move_window_to_workspace(
            before[1],
            WorkspaceId::new(1),
            tessera_core::observed::MoveOrigin::User,
        )
        .unwrap();
    assert_eq!(
        session.tiled_window_ids(output),
        before,
        "while it is pending"
    );
    session.drop_intent(before[1], tessera_core::WindowIntentKind::Workspace);
    session.observe(beside_an_output_without_workspaces(0));
    assert_eq!(session.tiled_window_ids(output), before);
}

#[test]
fn a_window_sent_away_just_before_its_output_gets_or_loses_workspaces_stays() {
    for spans in [true, false] {
        let mut session = Session::default();
        session.observe(on_three_workspaces(0, spans));
        session
            .move_window_to_workspace(
                WindowId::new(3),
                WorkspaceId::new(1),
                tessera_core::observed::MoveOrigin::User,
            )
            .unwrap();
        session.observe(on_three_workspaces(0, !spans));
        let tiled = session.tiled_window_ids(OutputId::new(2));
        assert_eq!(tiled.len(), 2, "without workspaces before: {spans}");
    }
}

/// A window that arrives on the active workspace goes last, as on another output.
#[test]
fn a_window_sent_to_the_active_workspace_goes_last() {
    let mut session = Session::default();
    session.update_policy(|policy| policy.new_windows_to_main = true);
    session.observe(on_three_workspaces(0, false));
    let ObservedChange::Rebuild(mut snapshot) = on_three_workspaces(0, false) else {
        unreachable!()
    };
    let elsewhere = WindowMembership::One(WorkspaceId::new(1));
    snapshot.windows.push(sample_window(9, 1, elsewhere));
    session.observe(ObservedChange::Rebuild(snapshot));
    session
        .move_window_to_workspace(
            WindowId::new(9),
            WorkspaceId::new(0),
            tessera_core::observed::MoveOrigin::User,
        )
        .unwrap();
    assert_eq!(
        session.tiled_window_ids(OutputId::new(1)),
        [1, 2, 9].map(WindowId::new)
    );
}

#[test]
fn a_drag_on_an_output_without_workspaces_keeps_the_splits_of_the_active_workspace() {
    let output = OutputId::new(2);
    let mut session = session_with(
        LayoutMemory::PerWorkspace,
        ArrangementMode::IndependentPerOutput,
    );
    for ws in [0, 1] {
        session.observe(on_three_workspaces(ws, false));
        session.set_output_layout(output, LayoutId::Bsp);
        session.sync_bsp_trees();
    }
    let hidden = (WorkspaceId::new(1), output);
    let tree = session.areas.get_mut(&hidden).unwrap().bsp.as_mut();
    tree.unwrap().remove(WindowId::new(4));
    let before = session.areas[&hidden].bsp.clone();
    session.observe(on_three_workspaces(1, true));
    session.sync_bsp_trees();
    let origin = session.drag_origin(WindowId::new(3)).unwrap();
    session.return_to_origin(origin);
    assert_eq!(session.areas[&hidden].bsp, before);
}

/// Output 2 without a layout of its own takes the shared one of the first workspace, which it
/// shows, and not the one of the active workspace.
#[test]
fn an_output_without_workspaces_takes_the_layout_of_the_first_one() {
    let output = OutputId::new(2);
    let mut session = session_with(
        LayoutMemory::PerWorkspace,
        ArrangementMode::IndependentPerOutput,
    );
    for (ws, layout) in [(0, LayoutId::Wide), (2, LayoutId::Column)] {
        let mut entry = tessera_core::model::SlotLayout::default();
        entry.pick(layout);
        session.store_layout(Some(WorkspaceId::new(ws)), None, entry);
    }
    session.observe(on_three_workspaces(2, true));
    assert_eq!(
        session.effective(Some(output)).layout(),
        LayoutId::Wide,
        "shown"
    );
    let ratio = Command::OnOutput {
        output,
        command: Box::new(Command::SetMainPaneRatio(0.7)),
    };
    apply_command(&mut session, ratio).unwrap();
    let stored = session.stored_layout(Some(WorkspaceId::new(0)), Some(output));
    assert_eq!(stored.unwrap().layout(), LayoutId::Wide, "stored");
}

#[test]
fn one_layout_for_every_workspace_keeps_the_main_pane_of_an_output_without_workspaces() {
    let ratio = |spans: bool| {
        let mut session = session_with(LayoutMemory::PerWorkspace, ArrangementMode::Shared);
        let ObservedChange::Rebuild(mut snapshot) = on_three_workspaces(1, spans) else {
            unreachable!()
        };
        // The options that all outputs share are remembered under output 0.
        let first = OutputId::new(0);
        for output in &mut snapshot.outputs {
            if output.id == OutputId::new(2) {
                output.id = first;
            }
        }
        snapshot.outputs_on_every_workspace.fill(first);
        snapshot.windows.truncate(2);
        session.observe(ObservedChange::Rebuild(snapshot));
        for command in [
            Command::SelectLayout(LayoutId::Column),
            Command::SetMainPaneRatio(0.7),
            Command::SelectLayout(LayoutId::Wide),
            Command::SetLayoutMemory(LayoutMemory::Global),
            Command::SelectLayout(LayoutId::Column),
        ] {
            apply_command(&mut session, command).unwrap();
        }
        session.effective(None).options.main_pane_ratio
    };
    assert_eq!(ratio(true), ratio(false));
}

/// Output 2 shows the first workspace while workspace 1 is active. A choice for the first
/// workspace is on screen at once, and a choice for the active one is not for output 2.
#[test]
fn a_layout_choice_reaches_an_output_without_workspaces() {
    let output = OutputId::new(2);
    let on = |ws, layout| Command::SetWorkspaceOutputLayout {
        workspace: WorkspaceId::new(ws),
        output,
        layout,
    };
    let area = |ws, layout| Command::SetWorkspaceLayout {
        workspace: WorkspaceId::new(ws),
        layout,
    };
    let retiles = |commands: &[Command]| {
        let mut session = session_with(
            LayoutMemory::PerWorkspace,
            ArrangementMode::IndependentPerOutput,
        );
        for (ws, layout) in [(0, LayoutId::Tall), (1, LayoutId::Column)] {
            session.observe(on_three_workspaces(ws, false));
            apply_command(&mut session, on(ws, layout)).unwrap();
        }
        session.observe(on_three_workspaces(1, true));
        assert_eq!(session.effective(Some(output)).layout(), LayoutId::Tall);
        let mut effects = Vec::new();
        for command in commands {
            effects = apply_command(&mut session, command.clone())
                .unwrap()
                .effects;
        }
        let hidden = session.stored_layout(Some(WorkspaceId::new(1)), Some(output));
        assert_eq!(hidden.unwrap().layout(), LayoutId::Column, "{commands:?}");
        let retiled = effects.contains(&tessera_core::commands::Effect::Retile { output });
        (session.effective(Some(output)).layout(), retiled)
    };
    let mut tall = tessera_core::model::SlotLayout::default();
    tall.pick(LayoutId::Tall);
    let undo = Command::RestoreSlot {
        workspace: Some(WorkspaceId::new(0)),
        output: Some(output),
        entry: tall,
    };
    let wide = LayoutId::Wide;
    assert_eq!(retiles(&[on(0, wide)]), (wide, true), "the monitor");
    assert_eq!(
        retiles(&[area(0, wide)]),
        (wide, true),
        "the first workspace"
    );
    assert_eq!(
        retiles(&[area(1, wide)]).0,
        LayoutId::Tall,
        "the active workspace"
    );
    assert_eq!(
        retiles(&[on(0, wide), undo]),
        (LayoutId::Tall, true),
        "undo"
    );
}

/// The output never had a layout of its own on workspace 1, so it takes the last one chosen there.
#[test]
fn an_output_that_gets_workspaces_shows_the_last_layout_chosen_for_the_active_one() {
    let output = OutputId::new(2);
    let mut session = session_with(
        LayoutMemory::PerWorkspace,
        ArrangementMode::IndependentPerOutput,
    );
    session.observe(on_three_workspaces(1, true));
    for layout in [LayoutId::Wide, LayoutId::Column] {
        let workspace = WorkspaceId::new(1);
        apply_command(
            &mut session,
            Command::SetWorkspaceLayout { workspace, layout },
        )
        .unwrap();
    }
    session.observe(on_three_workspaces(1, false));
    assert_eq!(session.effective(Some(output)).layout(), LayoutId::Column);
}

/// The first workspace goes and each other one takes the number before its own.
#[test]
fn an_output_without_workspaces_keeps_its_lines_when_the_first_workspace_goes() {
    let (own, spanning) = (OutputId::new(1), OutputId::new(2));
    let id = WorkspaceId::new;
    let mut session = session_with(
        LayoutMemory::PerWorkspace,
        ArrangementMode::IndependentPerOutput,
    );
    session.observe(on_three_workspaces(1, true));
    for (workspace, weight) in [(0, 300), (1, 400), (2, 500)] {
        for output in [own, spanning] {
            let area = session.areas.entry((id(workspace), output)).or_default();
            area.weights.insert(LayoutId::Column, vec![weight]);
        }
    }
    session.renumber_workspaces(&[(id(1), id(0)), (id(2), id(1))].into());
    let lines = |workspace, output| session.areas[&(id(workspace), output)].weights.clone();
    let of = |weight: u16| [(LayoutId::Column, vec![weight])].into();
    assert_eq!(lines(0, own), of(400));
    assert_eq!(lines(1, own), of(500));
    assert_eq!(lines(0, spanning), of(300), "it shows the same windows");
    assert_eq!(lines(1, spanning), of(500));
}

#[test]
fn first_frame_uses_the_centre_and_the_last_pixel_of_each_screen() {
    use tessera_core::observed::InitialFrame;
    let screen = rect(100, 100, 200, 200);
    let work = rect(110, 110, 180, 180);
    for (x, y) in [(80, 80), (279, 279), (100, 279), (279, 100)] {
        let frame = rect(x, y, 40, 40);
        let saved = InitialFrame {
            frame,
            extents: None,
        };
        assert_eq!(saved.target(None, [(screen, work)]), frame);
    }
    for (x, y) in [(280, 280), (280, 260), (260, 280)] {
        let saved = InitialFrame {
            frame: rect(x, y, 40, 40),
            extents: None,
        };
        assert_eq!(saved.target(None, [(screen, work)]), rect(250, 250, 40, 40));
    }
}

#[test]
fn a_reconnected_output_can_stop_spanning_workspaces() {
    let mut session = Session::default();
    let id = OutputId::new(1);
    let connected = || {
        base_snapshot(
            vec![sample_output(1, rect(0, 0, 1920, 1080), None)],
            vec![],
            0,
        )
    };
    let mut shared = connected();
    shared.outputs_on_every_workspace.push(id);
    session.observe(ObservedChange::Rebuild(shared));
    assert!(session.spans_workspaces(id));
    session.observe(ObservedChange::Rebuild(base_snapshot(vec![], vec![], 0)));
    assert!(session.spans_workspaces(id));
    session.observe(ObservedChange::Rebuild(connected()));
    assert!(!session.spans_workspaces(id));
}

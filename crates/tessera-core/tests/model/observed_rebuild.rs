// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::Arc;

use tessera_core::observed::ParentRelation;
use tessera_core::observed::{FloatCause, OverflowFloat};

use tessera_core::commands::{Command, CoreError, WorkspaceTarget, apply_command};
use tessera_core::geometry::{CoordinateSpace, Insets, RationalScale, Rect, Rotation};
use tessera_core::handle::SessionEpoch;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{
    ArrangementMode, IdentityField, LayoutMemory, OutputId, OutputKey, Session, WorkspaceId,
};
use tessera_core::observed::{
    ObsSeq, Observed, ObservedChange, ObservedSnapshot, ObservedWindow, Output, Unobserved, Window,
    WindowIdentity, WindowMembership, Workspace,
};
use tessera_core::overflow::LearnedMinimum;

use crate::model::rects::rect;

fn sample_output(id: u32, frame: Rect, reported_work_area: Option<Rect>) -> Output {
    Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::NotProvided,
        ),
        id: OutputId::new(id),
        key: OutputKey::new(format!("DP-{id}")),
        name: format!("DP-{id}"),
        connector: None,
        frame: Some(frame),
        reported_work_area,
        work_area_provenance: reported_work_area.map(|_| tessera_core::OutputProvenance::Fresh),
        scale: Some(RationalScale::ONE),
        rotation: None,
        primary: id == 1,
        builtin: false,
    }
}

fn sample_window(id: u64, output: u32, membership: WindowMembership) -> Window {
    Window {
        observed: ObservedWindow {
            id: WindowId::new(id),
            output: OutputId::new(output),
            membership,
            frame: Some(rect(0, 0, 400, 300)),
            client: Some(rect(0, 0, 400, 300)),
            extents: Some(Insets::default()),
            identity: WindowIdentity {
                instance: Arc::from("term"),
                class: Arc::from("Term"),
                app_names: Arc::from([]),
                executable: Arc::from(""),
                class_field: IdentityField::WmClass,
            },
            own_process: Observed::Known(false),
            minimized: Observed::Known(false),
            off_space: Observed::Known(false),
            fullscreen: Observed::Known(false),
            maximized: Observed::Known(false),
            parent: ParentRelation::KnownNone,
            modal: Observed::Known(false),
            fixed_size: Observed::Known(false),
            minimum_size: Some(LearnedMinimum {
                width: 100,
                height: 100,
            }),
            maximum_size: None,
        },
        intent: Default::default(),
        model: Default::default(),
    }
}

fn base_snapshot(outputs: Vec<Output>, windows: Vec<Window>, ws: u32) -> ObservedSnapshot {
    let screen = rect(0, 0, 1920, 1080);
    ObservedSnapshot {
        epoch: SessionEpoch::initial(),
        screen: Some(screen),
        screen_space: Some(CoordinateSpace::from_output_with_rotation(
            screen,
            RationalScale::ONE,
            None,
        )),
        work_area_source: tessera_core::observed::WorkAreaSource::PlatformEnforcedReservation,
        class_field: IdentityField::WmClass,
        outputs,
        workspaces: vec![
            Workspace {
                id: WorkspaceId::new(0),
                name: "1".into(),
            },
            Workspace {
                id: WorkspaceId::new(1),
                name: "2".into(),
            },
        ],
        count_known: true,
        active_workspace: WorkspaceId::new(ws),
        outputs_on_every_workspace: Vec::new(),
        windows,
        active_window: None,
    }
}

/// Two windows on each of two outputs, seen on workspace `ws`; output 2 shows the same windows on
/// every workspace.
fn beside_an_output_without_workspaces(ws: u32) -> ObservedChange {
    let output = |id, x| {
        let frame = rect(x, 0, 1920, 1080);
        sample_output(id, frame, Some(frame))
    };
    let on =
        |id, output, ws| sample_window(id, output, WindowMembership::One(WorkspaceId::new(ws)));
    ObservedChange::Rebuild(ObservedSnapshot {
        outputs_on_every_workspace: vec![OutputId::new(2)],
        ..base_snapshot(
            vec![output(1, 0), output(2, 1920)],
            vec![on(1, 1, 0), on(2, 1, 0), on(3, 2, ws), on(4, 2, ws)],
            ws,
        )
    })
}

/// The same windows with three workspaces, `ws` active; output 2 has workspaces unless it `spans`.
fn on_three_workspaces(ws: u32, spans: bool) -> ObservedChange {
    let ObservedChange::Rebuild(mut snapshot) = beside_an_output_without_workspaces(ws) else {
        unreachable!()
    };
    snapshot.workspaces = [0, 1, 2]
        .map(|id| Workspace {
            id: WorkspaceId::new(id),
            name: String::new(),
        })
        .to_vec();
    if !spans {
        snapshot.outputs_on_every_workspace.clear();
    }
    ObservedChange::Rebuild(snapshot)
}

fn session_with(memory: LayoutMemory, arrangement: ArrangementMode) -> Session {
    let mut session = Session::default();
    for command in [
        Command::SetLayoutMemory(memory),
        Command::SelectArrangement(arrangement),
    ] {
        apply_command(&mut session, command).unwrap();
    }
    session
}

fn loses_its_workspaces_for_a_while(memory: LayoutMemory, arrangement: ArrangementMode) {
    let output = OutputId::new(2);
    let mut session = session_with(memory, arrangement);
    for (ws, layout) in [(0, LayoutId::Tall), (1, LayoutId::Wide), (2, LayoutId::Bsp)] {
        session.observe(on_three_workspaces(ws, false));
        for command in [
            Command::SelectLayout(LayoutId::Column),
            Command::SetMainPaneRatio(0.7),
            Command::SelectLayout(layout),
        ] {
            let command = Command::OnOutput {
                output,
                command: Box::new(command),
            };
            apply_command(&mut session, command).unwrap();
        }
        let area = session
            .areas
            .entry((WorkspaceId::new(ws), output))
            .or_default();
        let weight = u16::try_from(ws + 1).unwrap() * 100;
        area.weights.insert(LayoutId::Grid, vec![weight, 100]);
        area.bsp.get_or_insert_default().remember(&[300 + weight]);
    }
    let kept = |session: &Session| {
        let area = |area: &tessera_core::model::Area| {
            (
                area.weights.clone(),
                area.bsp.clone(),
                area.remembered_layouts.clone(),
            )
        };
        let areas = session.areas.iter().map(|(key, value)| (*key, area(value)));
        (session.layouts().clone(), areas.collect::<Vec<_>>())
    };
    session.observe(on_three_workspaces(0, false));
    let before = kept(&session);
    for (ws, spans) in [
        (0, true),
        (1, true),
        (2, true),
        (1, true),
        (1, false),
        (2, false),
    ] {
        session.observe(on_three_workspaces(ws, spans));
    }
    assert_eq!(kept(&session), before, "{memory:?} {arrangement:?}");
}

#[path = "observed_rebuild/reused_number.rs"]
mod reused_number;

#[path = "observed_rebuild/facts_and_intents.rs"]
mod facts_and_intents;
#[path = "observed_rebuild/inventory.rs"]
mod inventory;
#[path = "observed_rebuild/workspace_arrangements.rs"]
mod workspace_arrangements;
#[path = "observed_rebuild/workspace_topology.rs"]
mod workspace_topology;

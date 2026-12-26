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

#[test]
fn rebuild_replaces_all_observed_and_keeps_order() {
    let mut session = Session::default();
    let out1 = sample_output(1, rect(0, 0, 1920, 1080), Some(rect(0, 24, 1920, 1056)));
    let w1 = sample_window(1, 1, WindowMembership::One(WorkspaceId::new(0)));
    let w2 = sample_window(2, 1, WindowMembership::One(WorkspaceId::new(0)));
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1.clone()],
        vec![w1, w2],
        0,
    )));

    // Second rebuild reports windows in reversed backend order [w2, w1] plus a new w3,
    // and updates w1's minimized flag. Tiling order [1, 2] must be preserved, with 3 appended.
    let mut w1_updated = sample_window(1, 1, WindowMembership::One(WorkspaceId::new(0)));
    w1_updated.observed.minimized = Observed::Known(true);
    let w2_again = sample_window(2, 1, WindowMembership::One(WorkspaceId::new(0)));
    let w3_new = sample_window(3, 1, WindowMembership::One(WorkspaceId::new(0)));
    let delta = session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1],
        vec![w2_again, w1_updated, w3_new],
        0,
    )));

    let ids: Vec<u64> = session
        .area_members(WorkspaceId::new(0), OutputId::new(1))
        .into_iter()
        .map(WindowId::raw)
        .collect();
    assert_eq!(ids, vec![1, 2, 3]);
    assert!(
        session
            .window(WindowId::new(1))
            .unwrap()
            .observed
            .minimized
            .is_known_true()
    );
    assert_eq!(delta.windows_added, vec![WindowId::new(3)]);
    assert_eq!(delta.windows_changed, vec![WindowId::new(1)]);
}

#[test]
fn rebuild_keeps_the_automatic_float_with_the_slot_that_was_refused() {
    let mut session = Session::default();
    let window = || sample_window(1, 1, WindowMembership::One(WorkspaceId::new(0)));
    let output = sample_output(1, rect(0, 0, 1920, 1080), None);
    let rebuild =
        || ObservedChange::Rebuild(base_snapshot(vec![output.clone()], vec![window()], 0));
    session.observe(rebuild());
    let refused = tessera_core::overflow::LearnedMinimum {
        width: 500,
        height: 800,
    };
    let float = OverflowFloat { refused };
    let window = session.window_mut(WindowId::new(1)).unwrap();
    assert!(window.model.set_overflow_float(Some(float)));

    session.observe(rebuild());

    let cause = session.window(WindowId::new(1)).unwrap().float_cause();
    assert_eq!(cause, Some(FloatCause::Overflow(float)));
}

#[test]
fn rebuild_increments_observed_seq() {
    let mut session = Session::default();
    assert_eq!(session.observed_seq, ObsSeq::ZERO);

    session.observe(ObservedChange::Invalidate("test".into()));
    assert_eq!(session.observed_seq, ObsSeq::ZERO);
    assert!(session.validity.resync_required());

    session.observe(ObservedChange::Rebuild(base_snapshot(vec![], vec![], 0)));
    assert_eq!(session.observed_seq, ObsSeq::new(1));
    assert!(!session.validity.resync_required());

    session.observe(ObservedChange::Rebuild(base_snapshot(vec![], vec![], 0)));
    assert_eq!(session.observed_seq, ObsSeq::new(2));
}

#[test]
fn sticky_stays_all_across_workspace_switch_without_placement_delta() {
    let mut session = Session::default();
    let out1 = sample_output(1, rect(0, 0, 1920, 1080), Some(rect(0, 0, 1920, 1080)));
    let sticky = sample_window(10, 1, WindowMembership::All);

    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1.clone()],
        vec![sticky.clone()],
        0,
    )));
    // A sticky window floats, so no tile slot, yet it stays visible.
    assert!(session.tiled_window_ids(OutputId::new(1)).is_empty());
    assert_eq!(session.managed_window_count(), 1);

    let delta = session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1],
        vec![sticky],
        1,
    )));
    assert!(delta.active_workspace_changed);
    assert!(delta.windows_changed.is_empty());
    assert_eq!(
        session
            .window(WindowId::new(10))
            .unwrap()
            .observed
            .membership,
        WindowMembership::All
    );
    assert!(session.tiled_window_ids(OutputId::new(1)).is_empty());
    assert_eq!(session.managed_window_count(), 1);
}

#[test]
fn work_area_applies_ignore_menu_bar_and_struts() {
    let frame = rect(0, 0, 1920, 1080);
    let reported = rect(0, 28, 1920, 1052);
    let output = sample_output(1, frame, Some(reported));

    assert_eq!(
        output.work_area(
            false,
            tessera_core::observed::WorkAreaSource::PlatformEnforcedReservation
        ),
        Some(reported)
    );
    assert_eq!(
        output.work_area(
            true,
            tessera_core::observed::WorkAreaSource::PlatformEnforcedReservation
        ),
        Some(reported)
    );
    assert_eq!(
        output.work_area(
            true,
            tessera_core::observed::WorkAreaSource::TesseraComputedFromReservations
        ),
        Some(frame)
    );
}

#[test]
fn coordinate_space_is_computed_from_area_scale_rotation() {
    let frame = rect(100, 0, 2560, 1440);
    let reported = rect(100, 32, 2560, 1408);
    let scale = RationalScale::new(2, 1).unwrap();
    let mut output = sample_output(1, frame, Some(reported));
    output.scale = Some(scale);
    output.rotation = Some(Rotation::Rotate90);

    let space = output
        .coordinate_space(
            false,
            tessera_core::observed::WorkAreaSource::PlatformEnforcedReservation,
        )
        .unwrap();
    assert_eq!(
        space,
        CoordinateSpace::from_output_with_rotation(reported, scale, Some(Rotation::Rotate90))
    );
}

#[test]
fn an_unread_scale_leaves_the_output_without_a_coordinate_space() {
    let frame = rect(0, 0, 1920, 1080);
    let mut output = sample_output(1, frame, Some(frame));
    output.scale = None;

    assert_eq!(
        output.work_area(
            false,
            tessera_core::observed::WorkAreaSource::PlatformEnforcedReservation
        ),
        Some(frame)
    );
    assert_eq!(
        output.coordinate_space(
            false,
            tessera_core::observed::WorkAreaSource::PlatformEnforcedReservation,
        ),
        None
    );
}

#[test]
fn an_unread_scale_withholds_only_its_own_output() {
    let mut session = Session::default();
    session.set_work_area(OutputId::new(1), rect(0, 0, 1920, 1080));
    session.set_work_area(OutputId::new(2), rect(1920, 0, 1920, 1080));
    session.outputs[0].scale = None;

    assert_eq!(session.output_coordinate_space(OutputId::new(1)), None);
    assert!(session.output_coordinate_space(OutputId::new(2)).is_some());
}

#[test]
fn count_known_false_is_not_zero() {
    let mut session = Session::default();
    let mut snap = base_snapshot(vec![], vec![], 0);
    snap.workspaces.clear();
    snap.count_known = false;

    session.observe(ObservedChange::Rebuild(snap));
    assert_eq!(session.workspace_count(), None);
}

#[test]
fn no_output_uses_screen_fallback() {
    let mut session = Session::default();
    let screen = rect(0, 0, 1280, 720);
    let mut snap = base_snapshot(vec![], vec![], 0);
    snap.screen = Some(screen);
    snap.screen_space = Some(CoordinateSpace::from_output_with_rotation(
        screen,
        RationalScale::ONE,
        None,
    ));

    session.observe(ObservedChange::Rebuild(snap));
    assert_eq!(session.output_work_area(OutputId::new(0)), Some(screen));
    assert_eq!(
        session.output_coordinate_space(OutputId::new(0)),
        Some(CoordinateSpace::from_output_with_rotation(
            screen,
            RationalScale::ONE,
            None,
        ))
    );
}

#[test]
fn move_window_to_output_writes_intent_and_observed_follows_snapshot() {
    let mut session = Session::default();
    let out1 = sample_output(1, rect(0, 0, 1920, 1080), Some(rect(0, 0, 1920, 1080)));
    let out2 = sample_output(
        2,
        rect(1920, 0, 1920, 1080),
        Some(rect(1920, 0, 1920, 1080)),
    );
    let w1 = sample_window(1, 1, WindowMembership::One(WorkspaceId::new(0)));
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1.clone(), out2.clone()],
        vec![w1],
        0,
    )));

    session
        .move_window_to_output(WindowId::new(1), OutputId::new(2))
        .expect("the output exists");

    // The command writes intent: the observed half waits for a snapshot,
    // while readers already answer with the pending target.
    let win = session.window(WindowId::new(1)).unwrap();
    assert_eq!(win.observed.output, OutputId::new(1));
    assert_eq!(
        win.intent
            .output
            .map(|intent| (intent.value, intent.issued_after)),
        Some((OutputId::new(2), ObsSeq::new(1)))
    );
    assert_eq!(win.output(), OutputId::new(2));

    // A snapshot still reporting the old output cannot confirm the intent.
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1.clone(), out2.clone()],
        vec![sample_window(
            1,
            1,
            WindowMembership::One(WorkspaceId::new(0)),
        )],
        0,
    )));
    let win = session.window(WindowId::new(1)).unwrap();
    assert_eq!(win.observed.output, OutputId::new(1));
    assert!(win.intent.output.is_some());
    assert_eq!(win.output(), OutputId::new(2));

    // A newer snapshot reporting the new output confirms and clears it.
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1, out2],
        vec![sample_window(
            1,
            2,
            WindowMembership::One(WorkspaceId::new(0)),
        )],
        0,
    )));
    let win = session.window(WindowId::new(1)).unwrap();
    assert_eq!(win.observed.output, OutputId::new(2));
    assert!(win.intent.output.is_none());
}

#[test]
fn an_update_that_does_not_carry_a_protected_fact_keeps_it_known_true() {
    let out = sample_output(1, rect(0, 0, 1920, 1080), None);
    let workspace = WindowMembership::One(WorkspaceId::new(0));
    let mut session = Session::default();
    let mut known = sample_window(1, 1, workspace.clone());
    known.observed.minimized = Observed::Known(true);
    known.observed.fullscreen = Observed::Known(true);
    known.observed.maximized = Observed::Known(true);
    known.observed.off_space = Observed::Known(true);
    known.observed.modal = Observed::Known(true);
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out.clone()],
        vec![known],
        0,
    )));

    let unread = Observed::Unknown(Unobserved::Unread);
    let mut stale = sample_window(1, 1, workspace);
    stale.observed.minimized = unread;
    stale.observed.fullscreen = unread;
    stale.observed.maximized = unread;
    stale.observed.off_space = unread;
    stale.observed.modal = unread;
    let delta = session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out],
        vec![stale],
        0,
    )));

    let observed = &session.window(WindowId::new(1)).unwrap().observed;
    assert_eq!(observed.minimized, Observed::Known(true));
    assert_eq!(observed.fullscreen, Observed::Known(true));
    assert_eq!(observed.maximized, Observed::Known(true));
    assert_eq!(observed.off_space, Observed::Known(true));
    assert_eq!(observed.modal, unread, "modal is not a protected fact");
    assert_eq!(delta.windows_changed, vec![WindowId::new(1)]);
}

#[test]
fn an_unknown_update_does_not_overwrite_a_known_false_fact_with_true() {
    let out = sample_output(1, rect(0, 0, 1920, 1080), None);
    let workspace = WindowMembership::One(WorkspaceId::new(0));
    let mut session = Session::default();
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out.clone()],
        vec![sample_window(1, 1, workspace.clone())],
        0,
    )));
    let unread = Observed::Unknown(Unobserved::Unread);
    let mut stale = sample_window(1, 1, workspace);
    stale.observed.minimized = unread;
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out],
        vec![stale],
        0,
    )));

    assert_eq!(
        session.window(WindowId::new(1)).unwrap().observed.minimized,
        unread,
        "only a known-true fact is protected"
    );
}

#[test]
fn zero_extents_are_known_and_differ_from_unreported_ones() {
    let out = sample_output(1, rect(0, 0, 1920, 1080), None);
    let workspace = WindowMembership::One(WorkspaceId::new(0));
    let mut zero = sample_window(1, 1, workspace.clone());
    zero.observed.extents = Some(Insets::default());
    let mut unreported = sample_window(2, 1, workspace);
    unreported.observed.extents = None;
    let mut session = Session::default();
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out],
        vec![zero, unreported],
        0,
    )));

    let extents = |id| session.window(WindowId::new(id)).unwrap().observed.extents;
    assert_eq!(extents(1), Some(Insets::default()));
    assert_eq!(extents(2), None);
}

#[test]
fn rebuild_drops_the_zoom_of_a_window_that_is_gone() {
    let mut session = Session::default();
    let out1 = sample_output(1, rect(0, 0, 1920, 1080), None);
    let window = |id| sample_window(id, 1, WindowMembership::One(WorkspaceId::new(0)));
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1.clone()],
        vec![window(1), window(2)],
        0,
    )));
    session.zoomed_window = Some(WindowId::new(2));

    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1.clone()],
        vec![window(1), window(2)],
        0,
    )));
    assert_eq!(session.zoomed_window, Some(WindowId::new(2)));

    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1.clone()],
        vec![window(1)],
        0,
    )));
    assert_eq!(session.zoomed_window, None);

    // A new window reusing the id is not zoomed.
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out1],
        vec![window(1), window(2)],
        0,
    )));
    assert_eq!(session.zoomed_window, None);
}

#[test]
fn unknown_membership_is_on_no_workspace_and_not_sticky() {
    let unknown = WindowMembership::Unknown(Unobserved::Unread);
    let active = WorkspaceId::new(1);
    assert!(!unknown.is_sticky());
    assert!(!unknown.contains(active));
    assert_eq!(unknown.workspace_or(active), active);
}

#[test]
fn an_update_that_does_not_read_membership_keeps_the_known_one() {
    let out = sample_output(1, rect(0, 0, 1920, 1080), None);
    let workspace = WindowMembership::One(WorkspaceId::new(0));
    let mut session = Session::default();
    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out.clone()],
        vec![sample_window(1, 1, workspace.clone())],
        0,
    )));

    session.observe(ObservedChange::Rebuild(base_snapshot(
        vec![out],
        vec![sample_window(
            1,
            1,
            WindowMembership::Unknown(Unobserved::Unread),
        )],
        0,
    )));

    assert_eq!(
        session
            .window(WindowId::new(1))
            .unwrap()
            .observed
            .membership,
        workspace
    );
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

/// The desktop does not move a window of such an output to a workspace, so its tile stays.
#[test]
fn a_window_without_workspaces_sent_to_one_keeps_its_place() {
    let mut session = Session::default();
    session.observe(beside_an_output_without_workspaces(0));
    let output = OutputId::new(2);
    let before = session.tiled_window_ids(output);
    session
        .move_window_to_workspace(before[1], WorkspaceId::new(1))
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
            .move_window_to_workspace(WindowId::new(3), WorkspaceId::new(1))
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
        .move_window_to_workspace(WindowId::new(9), WorkspaceId::new(0))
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

#[path = "observed_rebuild/reused_number.rs"]
mod reused_number;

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

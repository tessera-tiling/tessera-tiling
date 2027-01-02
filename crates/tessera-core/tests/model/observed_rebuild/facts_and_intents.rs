// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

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
        .move_window_to_output(
            WindowId::new(1),
            OutputId::new(2),
            tessera_core::observed::MoveOrigin::User,
        )
        .expect("the output exists");

    // The command writes intent: the observed half waits for a snapshot,
    // while readers already answer with the pending target.
    let win = session.window(WindowId::new(1)).unwrap();
    assert_eq!(win.observed.output, OutputId::new(1));
    assert_eq!(
        win.intent
            .output
            .as_ref()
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

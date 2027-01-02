// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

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

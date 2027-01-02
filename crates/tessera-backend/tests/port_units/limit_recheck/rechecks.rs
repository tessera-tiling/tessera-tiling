// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_backend_test_support::assert_eq;

#[rstest::rstest]
#[case::maximum(900, 520, true)]
#[case::minimum(400, 506, false)]
fn limit_recheck_reaches_the_client_after_a_clamped_reply(
    #[case] requested: u32,
    #[case] reached: u32,
    #[case] maximum: bool,
) {
    let clock = FakeClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger = FrameRequestLedger::new(timings, timings.settle);
    let client = Client::default();
    let plain = |frame| ObservedFrame {
        frame,
        extents: None,
    };
    let mut session = Session::default();
    let output = OutputId::new(0);
    let area = if maximum { 1800 } else { 800 };
    session.set_work_area(output, frame(area));
    session.set_output_layout(output, LayoutId::Column);
    session.update_policy(|policy| policy.window_frame_margins.enabled = false);
    inventory(&mut session, frame(700), area);
    assert!(matches!(
        request_frame(
            &mut ledger,
            &client,
            ID,
            frame(requested),
            plain(frame(700)),
            OnReplace::Coalesce,
            clock.now()
        )
        .unwrap(),
        Submission::Send
    ));
    clock.advance(timings.settle + Duration::from_millis(1));
    let answer = settle_pending(
        &mut ledger,
        &client,
        &Read(frame(reached)),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap();
    assert_eq!(answer.len(), 1);
    assert_eq!(answer[0].status, GeometryStatus::Clamped);
    let duplicate = request_frame(
        &mut ledger,
        &client,
        ID,
        frame(requested),
        plain(frame(reached)),
        OnReplace::Coalesce,
        clock.now(),
    )
    .unwrap();
    assert!(
        matches!(duplicate, Submission::Answered(outcome) if outcome.status == GeometryStatus::Suppressed)
    );
    assert_eq!(client.0.borrow().len(), 1);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: answer[0].requested,
        effective: answer[0].effective,
        status: SettleStatus::Clamped,
    });
    inventory(&mut session, frame(reached), area);
    let (_, recheck) = session
        .size_measurement_request(ID, frame(reached))
        .expect("fresh inventory schedules a recheck");
    let result = request_frame(
        &mut ledger,
        &client,
        ID,
        recheck,
        plain(frame(reached)),
        OnReplace::Coalesce,
        clock.now(),
    )
    .unwrap();
    assert!(
        matches!(result, Submission::Send),
        "the recheck did not reach the client: {result:?}"
    );
    assert_eq!(client.0.borrow().len(), 2);
    clock.advance(timings.settle + Duration::from_millis(1));
    let confirmed = settle_pending(
        &mut ledger,
        &client,
        &Read(frame(reached)),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap();
    assert_eq!(confirmed.len(), 1);
    assert_eq!(confirmed[0].status, GeometryStatus::Rejected);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: recheck,
        effective: frame(reached),
        status: SettleStatus::Rejected,
    });
    inventory(&mut session, frame(reached), area);
    assert!(session.corroborate_size_reply(ID, frame(requested), frame(reached)));
    if maximum {
        assert_eq!(session.maximum_ceiling(ID).width, reached);
        let placements = session.placements_for_output(output).unwrap();
        assert_eq!(
            placements
                .iter()
                .find(|p| p.window == ID)
                .unwrap()
                .frame
                .width(),
            reached
        );
        assert_eq!(
            placements
                .iter()
                .find(|p| p.window == WindowId::new(8))
                .unwrap()
                .frame
                .width(),
            1800 - reached
        );
    } else {
        assert_eq!(session.minimum_floor(ID).width, reached);
        let placements = session.placements_for_output(output).unwrap();
        let bounded = placements.iter().find(|p| p.window == ID).unwrap().frame;
        let neighbor = placements
            .iter()
            .find(|p| p.window == WindowId::new(8))
            .unwrap()
            .frame;
        assert_eq!(bounded.width(), 506);
        assert_eq!(neighbor.width(), 294);
        assert!(
            bounded.x() + bounded.width() as i32 <= neighbor.x()
                || neighbor.x() + neighbor.width() as i32 <= bounded.x()
        );
    }
    inventory(&mut session, frame(reached), area);
    assert_eq!(session.size_measurement_request(ID, frame(reached)), None);
    assert_eq!(client.0.borrow().len(), 2);
}

#[test]
fn limit_recheck_never_sends_or_learns_while_the_window_is_dragged() {
    let clock = FakeClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut ledger = FrameRequestLedger::new(timings, timings.settle);
    let client = Client::default();
    let mut session = Session::default();
    inventory(&mut session, frame(520), 1800);
    let first = SettleOutcome {
        window: ID,
        requested: frame(900),
        effective: frame(520),
        status: SettleStatus::Clamped,
    };
    session.measure_size_reply(first);
    inventory(&mut session, frame(520), 1800);
    let (_, target) = session.size_measurement_request(ID, frame(520)).unwrap();
    ledger.set_dragged(Some(ID));
    let answer = request_frame(
        &mut ledger,
        &client,
        ID,
        target,
        ObservedFrame {
            frame: frame(520),
            extents: None,
        },
        OnReplace::Coalesce,
        clock.now(),
    )
    .unwrap();
    let Submission::Answered(answer) = answer else {
        panic!("drag must be suppressed")
    };
    assert_eq!(answer.status, GeometryStatus::Suppressed);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: answer.requested,
        effective: answer.effective,
        status: SettleStatus::Suppressed,
    });
    inventory(&mut session, frame(520), 1800);
    assert!(!session.corroborate_size_reply(ID, frame(900), frame(520)));
    assert_eq!(session.maximum_ceiling(ID).width, 0);
    assert!(client.0.borrow().is_empty());
}

#[test]
fn an_opening_sample_waits_for_an_active_height_recheck() {
    use std::collections::HashSet;
    use tessera_core::conciliation::{
        Correction, LayoutConciliator, MeasurementPurpose, ObservedWindow, RetryPolicy,
    };
    use tessera_core::layout::Placement;
    let clock = FakeClock::new();
    let mut session = Session::default();
    inventory(&mut session, frame(520), 1800);
    let first = SettleOutcome {
        window: ID,
        requested: frame(900),
        effective: frame(520),
        status: SettleStatus::Rejected,
    };
    let mut conc = LayoutConciliator::new(RetryPolicy::default());
    conc.plan_frames(&[Placement {
        window: ID,
        frame: first.requested,
    }]);
    let seen = [ObservedWindow {
        window: ID,
        frame: first.effective,
        workspace: WorkspaceId::new(0),
        mapped: true,
        fullscreen: false,
    }];
    let held = HashSet::new();
    conc.reconcile(&seen, &held, clock.now());
    conc.settle(first);
    let height = Rect::new(0, 0, 900, 1000).unwrap();
    assert!(conc.measure_frame(
        ID,
        first.requested,
        height,
        MeasurementPurpose::RecheckHeight
    ));
    assert!(!conc.measure_frame(
        ID,
        first.requested,
        frame(710),
        MeasurementPurpose::ConfirmLimit(first)
    ));
    conc.reconcile(&seen, &held, clock.now());
    session.measure_size_reply(first);
    inventory(&mut session, first.effective, 1800);
    let (sample, midpoint) = session
        .size_measurement_request(ID, first.effective)
        .unwrap();
    assert!(!conc.measure_frame(
        ID,
        first.requested,
        midpoint,
        MeasurementPurpose::ConfirmLimit(sample)
    ));
    session.defer_size_measurement(ID);
    let moved = Rect::new(1, 0, 520, 800).unwrap();
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: height,
        effective: moved,
        status: SettleStatus::Rejected,
    });
    conc.settle(SettleOutcome {
        window: ID,
        requested: height,
        effective: moved,
        status: SettleStatus::Rejected,
    });
    let after = [ObservedWindow {
        window: ID,
        frame: moved,
        workspace: WorkspaceId::new(0),
        mapped: true,
        fullscreen: false,
    }];
    conc.reconcile(&after, &held, clock.now());
    inventory(&mut session, moved, 1800);
    let (sample, retried) = session.size_measurement_request(ID, moved).unwrap();
    assert_eq!(retried, midpoint);
    assert!(conc.measure_frame(
        ID,
        first.requested,
        midpoint,
        MeasurementPurpose::ConfirmLimit(sample)
    ));
    assert_eq!(
        conc.reconcile(&after, &held, clock.now()).corrections,
        vec![Correction::RequestFrame {
            window: ID,
            frame: midpoint,
            movement: None,
        }]
    );
}

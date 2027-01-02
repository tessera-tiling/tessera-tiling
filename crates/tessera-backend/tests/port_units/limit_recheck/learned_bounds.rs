// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_backend_test_support::assert_eq;

#[test]
fn fixed_main_window_gives_its_unused_width_to_both_stack_windows() {
    use std::collections::HashSet;
    use tessera_core::conciliation::{
        Correction, LayoutConciliator, MeasurementPurpose, ObservedWindow, RetryPolicy,
    };

    let clock = FakeClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut backend = FrameRequestLedger::new(timings, timings.settle);
    let client = Client::default();
    let mut session = Session::default();
    let output = OutputId::new(0);
    let workspace = WorkspaceId::new(0);
    let main = WindowId::new(1);
    let area = Rect::new(5, 45, 1790, 1119).unwrap();
    let fixed = Rect::new(5, 45, 740, 1119).unwrap();
    let upper = Rect::new(1196, 45, 599, 557).unwrap();
    let lower = Rect::new(1196, 607, 599, 557).unwrap();
    let snapshot = |current| {
        let windows = [
            (main, current),
            (WindowId::new(3), upper),
            (WindowId::new(5), lower),
        ]
        .into_iter()
        .map(|(id, frame)| {
            let mut window = Window::new(id, output, workspace);
            window.observed.frame = Some(frame);
            window
        })
        .collect();
        ObservedSnapshot {
            epoch: SessionEpoch::initial(),
            screen: Some(area),
            screen_space: None,
            work_area_source: WorkAreaSource::PlatformEnforcedReservation,
            class_field: IdentityField::WmClass,
            outputs: Vec::new(),
            workspaces: Vec::new(),
            count_known: false,
            active_workspace: workspace,
            outputs_on_every_workspace: Vec::new(),
            windows,
            active_window: Some(main),
        }
    };
    session.set_work_area(output, area);
    session.set_output_layout(output, LayoutId::Tall);
    session.update_policy(|policy| policy.window_frame_margins.enabled = false);
    session.observe(ObservedChange::Rebuild(snapshot(fixed)));
    let plan = session.placements_for_output(output).unwrap();
    let desired = plan.iter().find(|p| p.window == main).unwrap().frame;
    assert!(desired.width() > 740, "main target {desired:?}");
    let mut conc = LayoutConciliator::new(RetryPolicy::default());
    conc.plan_frames(&plan);
    let observed = |current| {
        vec![
            ObservedWindow {
                window: main,
                frame: current,
                workspace,
                mapped: true,
                fullscreen: false,
            },
            ObservedWindow {
                window: WindowId::new(3),
                frame: upper,
                workspace,
                mapped: true,
                fullscreen: false,
            },
            ObservedWindow {
                window: WindowId::new(5),
                frame: lower,
                workspace,
                mapped: true,
                fullscreen: false,
            },
        ]
    };
    let held = HashSet::new();
    assert!(
        conc.reconcile(&observed(fixed), &held, clock.now())
            .corrections
            .contains(&Correction::RequestFrame {
                window: main,
                frame: desired,
                movement: None,
            })
    );
    let seen = ObservedFrame {
        frame: fixed,
        extents: None,
    };
    assert!(matches!(
        request_frame(
            &mut backend,
            &client,
            main,
            desired,
            seen,
            OnReplace::Coalesce,
            clock.now()
        )
        .unwrap(),
        Submission::Send
    ));
    clock.advance(timings.settle + Duration::from_millis(1));
    let first = settle_pending(
        &mut backend,
        &client,
        &Read(fixed),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap()[0];
    assert_eq!(first.status, GeometryStatus::Rejected);
    let first = SettleOutcome {
        window: main,
        requested: desired,
        effective: fixed,
        status: SettleStatus::Rejected,
    };
    conc.settle(first);
    session.measure_size_reply(first);
    session.observe(ObservedChange::Rebuild(snapshot(fixed)));
    let (sample, midpoint) = session
        .size_measurement_request(main, fixed)
        .unwrap_or_else(|| panic!("no recheck for desired={desired:?}, fixed={fixed:?}"));
    let original = sample.requested;
    assert_ne!(midpoint, original, "the confirmation must reach the client");
    assert!(conc.measure_frame(
        main,
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(sample)
    ));
    assert!(
        conc.reconcile(&observed(fixed), &held, clock.now())
            .corrections
            .contains(&Correction::RequestFrame {
                window: main,
                frame: midpoint,
                movement: None,
            })
    );
    assert!(matches!(
        request_frame(
            &mut backend,
            &client,
            main,
            midpoint,
            seen,
            OnReplace::Coalesce,
            clock.now()
        )
        .unwrap(),
        Submission::Send
    ));
    clock.advance(timings.settle + Duration::from_millis(1));
    let second = settle_pending(
        &mut backend,
        &client,
        &Read(fixed),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap()[0];
    assert_eq!(second.status, GeometryStatus::Rejected);
    let second = SettleOutcome {
        window: main,
        requested: midpoint,
        effective: fixed,
        status: SettleStatus::Rejected,
    };
    conc.settle(second);
    session.measure_size_reply(second);
    session.observe(ObservedChange::Rebuild(snapshot(fixed)));
    assert!(session.corroborate_size_reply(main, original, fixed));
    assert_eq!(session.maximum_ceiling(main).width, 740);
    let final_plan = session.placements_for_output(output).unwrap();
    let main_frame = final_plan.iter().find(|p| p.window == main).unwrap().frame;
    assert_eq!(main_frame.width(), 740);
    for stack in final_plan.iter().filter(|p| p.window != main) {
        assert_eq!(stack.frame.x(), main_frame.x() + main_frame.width() as i32);
        assert_eq!(stack.frame.width(), area.width() - main_frame.width());
    }
    conc.plan_frames(&final_plan);
    let settled: Vec<_> = final_plan
        .iter()
        .map(|p| ObservedWindow {
            window: p.window,
            frame: p.frame,
            workspace,
            mapped: true,
            fullscreen: false,
        })
        .collect();
    for _ in 0..4 {
        clock.advance(Duration::from_secs(1));
        assert!(
            conc.reconcile(&settled, &held, clock.now())
                .corrections
                .is_empty()
        );
    }
    assert_eq!(client.0.borrow().len(), 2);
}

#[test]
fn a_late_larger_frame_removes_a_learned_maximum_and_restores_the_plan() {
    use std::collections::HashSet;
    use tessera_core::conciliation::{Correction, LayoutConciliator, ObservedWindow, RetryPolicy};
    let clock = FakeClock::new();
    let timings = BackendTimings::DEFAULT;
    let mut backend = FrameRequestLedger::new(timings, timings.settle);
    let client = Client::default();
    let before = ObservedFrame {
        frame: frame(520),
        extents: None,
    };
    let mut session = Session::default();
    let output = OutputId::new(0);
    session.set_work_area(output, frame(1800));
    session.set_output_layout(output, LayoutId::Column);
    session.update_policy(|policy| policy.window_frame_margins.enabled = false);
    inventory(&mut session, frame(520), 1800);
    let first = SettleOutcome {
        window: ID,
        requested: frame(900),
        effective: frame(520),
        status: SettleStatus::Rejected,
    };
    assert!(matches!(
        request_frame(
            &mut backend,
            &client,
            ID,
            first.requested,
            before,
            OnReplace::Coalesce,
            clock.now()
        )
        .unwrap(),
        Submission::Send
    ));
    clock.advance(timings.settle + Duration::from_millis(1));
    let first_answer = settle_pending(
        &mut backend,
        &client,
        &Read(frame(520)),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap();
    assert_eq!(first_answer[0].status, GeometryStatus::Rejected);
    session.measure_size_reply(first);
    inventory(&mut session, frame(520), 1800);
    let (sample, midpoint) = session.size_measurement_request(ID, frame(520)).unwrap();
    assert_eq!(sample, first);
    assert!(matches!(
        request_frame(
            &mut backend,
            &client,
            ID,
            midpoint,
            before,
            OnReplace::Coalesce,
            clock.now()
        )
        .unwrap(),
        Submission::Send
    ));
    clock.advance(timings.settle + Duration::from_millis(1));
    let second_answer = settle_pending(
        &mut backend,
        &client,
        &Read(frame(520)),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap();
    assert_eq!(second_answer[0].status, GeometryStatus::Rejected);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: midpoint,
        effective: frame(520),
        status: SettleStatus::Rejected,
    });
    inventory(&mut session, frame(520), 1800);
    assert!(session.corroborate_size_reply(ID, frame(900), frame(520)));
    assert_eq!(session.maximum_ceiling(ID).width, 520);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: frame(520),
        effective: frame(520),
        status: SettleStatus::Applied,
    });
    inventory(&mut session, frame(900), 1800);
    assert_eq!(session.disprove_observed_limits(ID), Some(output));
    assert_eq!(session.maximum_ceiling(ID).width, 0);
    let plan = session.placements_for_output(output).unwrap();
    assert_eq!(
        plan.iter().find(|p| p.window == ID).unwrap().frame.width(),
        900
    );
    let mut conc = LayoutConciliator::new(RetryPolicy::default());
    conc.plan_frames(&plan);
    let seen: Vec<_> = plan
        .iter()
        .map(|p| ObservedWindow {
            window: p.window,
            frame: if p.window == ID { frame(520) } else { p.frame },
            workspace: WorkspaceId::new(0),
            mapped: true,
            fullscreen: false,
        })
        .collect();
    let held = HashSet::new();
    let correction = Correction::RequestFrame {
        window: ID,
        frame: frame(900),
        movement: None,
    };
    assert!(
        conc.reconcile(&seen, &held, clock.now())
            .corrections
            .contains(&correction)
    );
    assert!(matches!(
        request_frame(
            &mut backend,
            &client,
            ID,
            frame(900),
            before,
            OnReplace::Coalesce,
            clock.now()
        )
        .unwrap(),
        Submission::Send
    ));
    clock.advance(timings.settle + Duration::from_millis(1));
    let late = settle_pending(
        &mut backend,
        &client,
        &Read(frame(520)),
        &Reread::EVERY_PASS,
        &[],
        clock.now(),
    )
    .unwrap();
    assert_eq!(late[0].status, GeometryStatus::Rejected);
    conc.settle(first);
    session.measure_size_reply(first);
    for _ in 0..10 {
        inventory(&mut session, frame(520), 1800);
        assert_eq!(session.size_measurement_request(ID, frame(520)), None);
        clock.advance(Duration::from_secs(1));
        assert!(
            conc.reconcile(&seen, &held, clock.now())
                .corrections
                .is_empty()
        );
    }
    assert_eq!(client.0.borrow().len(), 3);
    let delayed_midpoint = SettleOutcome {
        window: ID,
        requested: frame(900),
        effective: midpoint,
        status: SettleStatus::Rejected,
    };
    session.measure_size_reply(delayed_midpoint);
    inventory(&mut session, midpoint, 1800);
    assert_eq!(
        session.size_measurement_request(ID, midpoint),
        None,
        "a delayed prior midpoint must not start a new measurement"
    );
    let new_limit = SettleOutcome {
        window: ID,
        requested: frame(900),
        effective: frame(740),
        status: SettleStatus::Rejected,
    };
    session.measure_size_reply(new_limit);
    inventory(&mut session, frame(740), 1800);
    let (sample, recheck) = session
        .size_measurement_request(ID, frame(740))
        .expect("a different refusal is new evidence");
    assert_eq!(sample, new_limit);
    session.measure_size_reply(SettleOutcome {
        window: ID,
        requested: recheck,
        effective: frame(740),
        status: SettleStatus::Rejected,
    });
    inventory(&mut session, frame(740), 1800);
    assert!(session.corroborate_size_reply(ID, frame(900), frame(740)));
    assert_eq!(session.maximum_ceiling(ID).width, 740);
}

#[test]
fn a_smaller_observed_frame_removes_a_learned_minimum() {
    let mut session = Session::default();
    inventory(&mut session, frame(700), 1800);
    session.record_learned_minimum(
        ID,
        tessera_core::overflow::LearnedMinimum {
            width: 700,
            height: 0,
        },
    );
    inventory(&mut session, frame(600), 1800);
    assert_eq!(session.disprove_observed_limits(ID), Some(OutputId::new(0)));
    assert_eq!(session.minimum_floor(ID).width, 0);
}

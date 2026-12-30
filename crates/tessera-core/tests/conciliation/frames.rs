// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};

use tessera_core::conciliation::*;

use super::common::*;
use crate::conciliation::rects::rect;
use crate::conciliation::seams::*;

#[test]
fn the_first_plan_requests_every_unsatisfied_frame() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[
        place(wid(1), rect(0, 0, 100, 100)),
        place(wid(2), rect(100, 0, 100, 100)),
    ]);

    let r = c.reconcile(
        &[
            seen(wid(1), rect(0, 0, 80, 100)),
            seen(wid(2), rect(300, 0, 50, 100)),
        ],
        &none(),
        t0,
    );

    assert_eq!(
        r.corrections,
        vec![
            request(wid(1), rect(0, 0, 100, 100)),
            request(wid(2), rect(100, 0, 100, 100))
        ]
    );
    assert_eq!(
        r.divergences,
        vec![
            mismatch(wid(1), rect(0, 0, 100, 100), rect(0, 0, 80, 100), 1),
            mismatch(wid(2), rect(100, 0, 100, 100), rect(300, 0, 50, 100), 1),
        ]
    );
    assert!(!r.converged());
}

#[test]
fn an_already_observed_frame_is_not_requested() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);

    let r = c.reconcile(&[seen(wid(1), rect(0, 0, 100, 100))], &none(), t0);

    assert_silent(&r);
    assert_eq!(r.explained, vec![]);
    assert!(r.converged());
}

#[test]
fn an_outstanding_request_waits_for_its_deadline() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    assert_eq!(
        c.reconcile(&observed, &none(), t0).corrections,
        vec![request(wid(1), rect(0, 0, 100, 100))]
    );

    let r = c.reconcile(&observed, &none(), at(t0, 499));

    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.divergences, vec![]);
    assert_eq!(r.pending, vec![wid(1)]);
    assert!(!r.converged());
}

#[test]
fn a_frame_still_wrong_after_the_deadline_is_requested_again() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    c.reconcile(&observed, &none(), t0);

    let r = c.reconcile(&observed, &none(), at(t0, 500));

    assert_eq!(r.corrections, vec![request(wid(1), rect(0, 0, 100, 100))]);
    assert_eq!(
        r.divergences,
        vec![mismatch(
            wid(1),
            rect(0, 0, 100, 100),
            rect(0, 0, 80, 100),
            2
        )]
    );
    assert_eq!(r.pending, vec![]);

    // The rule's other trigger: an `Applied` answer the observation
    // contradicts is retried at once, without waiting for the deadline.
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.reconcile(&observed, &none(), t0);
    c.settle(outcome(
        wid(1),
        rect(0, 0, 100, 100),
        rect(0, 0, 100, 100),
        SettleStatus::Applied,
    ));

    let r = c.reconcile(&observed, &none(), at(t0, 10));

    assert_eq!(r.corrections, vec![request(wid(1), rect(0, 0, 100, 100))]);
    assert_eq!(
        r.divergences,
        vec![mismatch(
            wid(1),
            rect(0, 0, 100, 100),
            rect(0, 0, 80, 100),
            2
        )]
    );
}

#[test]
fn an_exhausted_frame_is_a_durable_divergence_until_its_cooldown_ends() {
    assert_eq!(
        RetryPolicy::default(),
        RetryPolicy {
            max_attempts: 2,
            settle_timeout: Duration::from_millis(500),
        }
    );
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    c.reconcile(&observed, &none(), t0);
    c.reconcile(&observed, &none(), at(t0, 500));

    let given_up = exhausted(mismatch(
        wid(1),
        rect(0, 0, 100, 100),
        rect(0, 0, 80, 100),
        2,
    ));
    let r = c.reconcile(&observed, &none(), at(t0, 1000));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.divergences, vec![given_up]);
    assert_eq!(r.pending, vec![]);
    assert!(!r.converged());
    assert_eq!(c.next_deadline(), Some(at(t0, 3000)));

    for millis in [1500, 2000, 2999] {
        c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_eq!(r.corrections, vec![], "at {millis} ms");
        assert_eq!(r.divergences, vec![given_up], "at {millis} ms");
    }
}

#[test]
fn exhausted_frame_is_retried_once_after_cooldown_then_quiet() {
    let t0 = Instant::now();
    let wanted = rect(0, 0, 100, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    let generation = c.generation(wid(1), &Order::Frame(wanted));
    c.reconcile(&observed, &none(), t0);
    c.reconcile(&observed, &none(), at(t0, 500));
    c.reconcile(&observed, &none(), at(t0, 1000));

    // The first cooldown is 2 s after the give-up: the budget is back.
    let r = c.reconcile(&observed, &none(), at(t0, 3000));
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
    assert_eq!(
        r.divergences,
        vec![mismatch(wid(1), wanted, rect(0, 0, 80, 100), 1)]
    );
    // The same budget and order: what was announced stays announced.
    assert_eq!(c.generation(wid(1), &Order::Frame(wanted)), generation);
    c.reconcile(&observed, &none(), at(t0, 3500));
    let r = c.reconcile(&observed, &none(), at(t0, 4000));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(
        r.divergences,
        vec![exhausted(mismatch(wid(1), wanted, rect(0, 0, 80, 100), 2))]
    );

    // Given up again at the frame it was re-armed at: quiet, no cooldown runs.
    assert_eq!(c.next_deadline(), None);
    for millis in [8000, 20_000, 40_000] {
        assert_silent(&c.reconcile(&observed, &none(), at(t0, millis)));
    }
    let now = 40_000;

    // A window that goes to the wanted frame ends the cooldown.
    let r = c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, now + 100));
    assert_silent(&r);
    assert_eq!(c.next_deadline(), None);
}

#[test]
fn a_clamped_outcome_explains_the_frame_and_stops_requests() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), t0);
    let clamped = outcome(
        wid(1),
        rect(0, 0, 100, 100),
        rect(0, 0, 80, 100),
        SettleStatus::Clamped,
    );
    c.settle(clamped);

    for millis in [10, 600, 5000] {
        c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
        let r = c.reconcile(
            &[seen(wid(1), rect(0, 0, 80, 100))],
            &none(),
            at(t0, millis),
        );
        assert_silent(&r);
        assert_eq!(r.explained, vec![clamped], "at {millis} ms");
        assert!(r.converged());
    }
}

#[test]
fn a_rejected_outcome_explains_the_frame_and_stops_requests() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), t0);
    let rejected = outcome(
        wid(1),
        rect(0, 0, 100, 100),
        rect(300, 0, 50, 100),
        SettleStatus::Rejected,
    );
    c.settle(rejected);

    for millis in [10, 600, 5000] {
        c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
        let r = c.reconcile(
            &[seen(wid(1), rect(300, 0, 50, 100))],
            &none(),
            at(t0, millis),
        );
        assert_silent(&r);
        assert_eq!(r.explained, vec![rejected], "at {millis} ms");
        assert!(r.converged());
    }
}

#[test]
fn a_late_outcome_for_an_old_frame_is_ignored() {
    let t0 = Instant::now();
    let old = rect(0, 0, 100, 100);
    let current = rect(0, 0, 200, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), old)]);
    c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), t0);
    c.plan_frames(&[place(wid(1), current)]);
    assert_eq!(
        c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), at(t0, 10))
            .corrections,
        vec![request(wid(1), current)]
    );

    c.settle(outcome(
        wid(1),
        old,
        rect(0, 0, 80, 100),
        SettleStatus::Clamped,
    ));
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    let r = c.reconcile(&observed, &none(), at(t0, 20));

    assert_eq!(r.explained, vec![]);
    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.pending, vec![wid(1)]);
    let r = c.reconcile(&observed, &none(), at(t0, 510));
    assert_eq!(r.explained, vec![]);
    assert_eq!(r.corrections, vec![request(wid(1), current)]);
    assert_eq!(
        r.divergences,
        vec![mismatch(wid(1), current, rect(0, 0, 80, 100), 2)]
    );
}

#[test]
fn a_new_frame_order_resets_the_budget() {
    let t0 = Instant::now();
    let first = rect(0, 0, 100, 100);
    let next = rect(0, 0, 200, 100);
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), first)]);
    c.reconcile(&observed, &none(), t0);
    c.reconcile(&observed, &none(), at(t0, 500));
    let given_up = exhausted(mismatch(wid(1), first, rect(0, 0, 80, 100), 2));
    assert_eq!(
        c.reconcile(&observed, &none(), at(t0, 1000)).divergences,
        vec![given_up]
    );

    // Planning the same frame again is not a new order.
    c.plan_frames(&[place(wid(1), first)]);
    let r = c.reconcile(&observed, &none(), at(t0, 1010));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.divergences, vec![given_up]);

    c.plan_frames(&[place(wid(1), next)]);
    let r = c.reconcile(&observed, &none(), at(t0, 1020));

    assert_eq!(r.corrections, vec![request(wid(1), next)]);
    assert_eq!(
        r.divergences,
        vec![mismatch(wid(1), next, rect(0, 0, 80, 100), 1)]
    );
}

#[test]
fn a_window_dropped_from_the_plan_is_never_corrected() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[
        place(wid(1), rect(0, 0, 100, 100)),
        place(wid(2), rect(100, 0, 100, 100)),
    ]);
    let r = c.reconcile(
        &[
            seen(wid(1), rect(0, 0, 80, 100)),
            seen(wid(2), rect(100, 0, 100, 100)),
        ],
        &none(),
        t0,
    );
    assert_eq!(r.corrections, vec![request(wid(1), rect(0, 0, 100, 100))]);

    // Window 1 turns floating while its request is outstanding, and the
    // user moves it.
    c.plan_frames(&[place(wid(2), rect(100, 0, 100, 100))]);
    let observed = [
        seen(wid(1), rect(500, 0, 300, 100)),
        seen(wid(2), rect(100, 0, 100, 100)),
    ];
    for millis in [10, 600, 1200, 5000] {
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_silent(&r);
        assert!(r.converged(), "at {millis} ms");
    }
}

#[test]
fn a_held_window_receives_no_correction() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];

    assert_silent(&c.reconcile(&observed, &held(wid(1)), t0));

    let r = c.reconcile(&observed, &none(), at(t0, 10));
    assert_eq!(r.corrections, vec![request(wid(1), rect(0, 0, 100, 100))]);

    // Held 90 ms after the request: 410 ms of its deadline are left, and
    // they do not run while the drag lasts.
    assert_silent(&c.reconcile(&observed, &held(wid(1)), at(t0, 100)));
    assert_silent(&c.reconcile(&observed, &held(wid(1)), at(t0, 2000)));

    let r = c.reconcile(&observed, &none(), at(t0, 2010));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.pending, vec![wid(1)]);
    let r = c.reconcile(&observed, &none(), at(t0, 2420));
    assert_eq!(r.corrections, vec![request(wid(1), rect(0, 0, 100, 100))]);
    assert_eq!(
        r.divergences,
        vec![mismatch(
            wid(1),
            rect(0, 0, 100, 100),
            rect(0, 0, 80, 100),
            2
        )]
    );
}

#[test]
fn a_decoration_change_does_not_spend_the_frame_order_budget() {
    let t0 = Instant::now();
    let frame = rect(0, 0, 100, 100);
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), frame)]);
    // The decoration change moved the frame: both attempts go to it.
    c.reconcile(&observed, &none(), t0);
    c.reconcile(&observed, &none(), at(t0, 500));
    assert_eq!(
        c.reconcile(&observed, &none(), at(t0, 1000)).divergences,
        vec![exhausted(mismatch(wid(1), frame, rect(0, 0, 80, 100), 2))]
    );

    c.renew_frame(wid(1));
    let r = c.reconcile(&observed, &none(), at(t0, 1010));

    assert_eq!(r.corrections, vec![request(wid(1), frame)]);
    assert_eq!(
        r.divergences,
        vec![mismatch(wid(1), frame, rect(0, 0, 80, 100), 1)]
    );
}

#[test]
fn an_unanswered_limit_probe_reports_the_displaced_window_after_its_budget() {
    let t0 = Instant::now();
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let clamped = rect(0, 0, 520, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), original)]);
    c.reconcile(&[seen(wid(1), clamped)], &none(), t0);
    let refusal = outcome(wid(1), original, clamped, SettleStatus::Rejected);
    c.settle(refusal);
    assert!(c.measure_frame(
        wid(1),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(refusal)
    ));
    let mut reported = false;
    for millis in [1, 501, 1001, 1501, 2001, 5001] {
        let result = c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, millis));
        reported |= result.divergences.iter().any(|d| {
            d.window == wid(1)
                && d.exhausted
                && matches!(d.kind, DivergenceKind::FrameMismatch { .. })
        });
    }
    assert!(
        reported,
        "an unanswered confirmation must not suppress the displacement forever"
    );
}

#[test]
fn accepted_midpoint_does_not_restore_before_the_inventory_observes_it() {
    let t0 = Instant::now();
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let clamped = rect(0, 0, 520, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), original)]);
    c.reconcile(&[seen(wid(1), clamped)], &none(), t0);
    c.settle(outcome(wid(1), original, clamped, SettleStatus::Rejected));
    assert!(c.measure_frame(
        wid(1),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(outcome(
            wid(1),
            original,
            clamped,
            SettleStatus::Rejected
        ))
    ));
    c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 1));
    c.settle(outcome(wid(1), midpoint, midpoint, SettleStatus::Applied));
    assert!(
        c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 2))
            .corrections
            .is_empty()
    );
    assert_eq!(
        c.reconcile(&[seen(wid(1), midpoint)], &none(), at(t0, 3))
            .corrections,
        vec![request(wid(1), original)]
    );
    c.settle(outcome(wid(1), original, original, SettleStatus::Applied));
    for millis in [4, 1000, 5000] {
        assert!(
            c.reconcile(&[seen(wid(1), original)], &none(), at(t0, millis))
                .corrections
                .is_empty()
        );
    }
}

#[test]
fn a_midpoint_that_reaches_a_different_size_restores_the_plan() {
    let t0 = Instant::now();
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let first = rect(0, 0, 520, 100);
    let second = rect(0, 0, 524, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), original)]);
    c.reconcile(&[seen(wid(1), first)], &none(), t0);
    c.settle(outcome(wid(1), original, first, SettleStatus::Clamped));
    assert!(c.measure_frame(
        wid(1),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(outcome(wid(1), original, first, SettleStatus::Clamped))
    ));
    c.reconcile(&[seen(wid(1), first)], &none(), at(t0, 1));
    c.settle(outcome(wid(1), midpoint, second, SettleStatus::Clamped));
    assert_eq!(
        c.reconcile(&[seen(wid(1), second)], &none(), at(t0, 2))
            .corrections,
        vec![request(wid(1), original)]
    );
    c.settle(outcome(wid(1), original, second, SettleStatus::Rejected));
    assert!(
        c.reconcile(&[seen(wid(1), second)], &none(), at(t0, 1000))
            .corrections
            .is_empty()
    );
}

#[test]
fn midpoint_observed_before_its_answer_still_restores_the_plan() {
    let t0 = Instant::now();
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let clamped = rect(0, 0, 520, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), original)]);
    c.reconcile(&[seen(wid(1), clamped)], &none(), t0);
    c.settle(outcome(wid(1), original, clamped, SettleStatus::Rejected));
    assert!(c.measure_frame(
        wid(1),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(outcome(
            wid(1),
            original,
            clamped,
            SettleStatus::Rejected
        ))
    ));
    c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 1));
    assert!(
        c.reconcile(&[seen(wid(1), midpoint)], &none(), at(t0, 2))
            .corrections
            .is_empty()
    );
    let answer = outcome(wid(1), midpoint, midpoint, SettleStatus::Applied);
    assert!(c.accepts_outcome(answer));
    c.settle(answer);
    assert_eq!(
        c.reconcile(&[seen(wid(1), midpoint)], &none(), at(t0, 3))
            .corrections,
        vec![request(wid(1), original)]
    );
    c.settle(outcome(wid(1), original, original, SettleStatus::Applied));
    for millis in [4, 1000, 5000] {
        assert!(
            c.reconcile(&[seen(wid(1), original)], &none(), at(t0, millis))
                .corrections
                .is_empty()
        );
    }
}

#[test]
fn dragging_during_measurement_rejects_its_late_answer() {
    let t0 = Instant::now();
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let clamped = rect(0, 0, 520, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), original)]);
    c.reconcile(&[seen(wid(1), clamped)], &none(), t0);
    c.settle(outcome(wid(1), original, clamped, SettleStatus::Clamped));
    assert!(c.measure_frame(
        wid(1),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(outcome(wid(1), original, clamped, SettleStatus::Clamped))
    ));
    assert_eq!(
        c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 1))
            .corrections,
        vec![request(wid(1), midpoint)]
    );
    let held = [wid(1)].into_iter().collect();
    assert!(
        c.reconcile(&[seen(wid(1), clamped)], &held, at(t0, 2))
            .corrections
            .is_empty()
    );
    let late = outcome(wid(1), midpoint, midpoint, SettleStatus::Applied);
    assert!(!c.accepts_outcome(late));
    c.settle(late);
    assert!(
        c.reconcile(&[seen(wid(1), midpoint)], &held, at(t0, 3))
            .corrections
            .is_empty()
    );
}

#[test]
fn a_closed_window_rejects_its_in_flight_measurement() {
    let t0 = Instant::now();
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let clamped = rect(0, 0, 520, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), original)]);
    c.reconcile(&[seen(wid(1), clamped)], &none(), t0);
    c.settle(outcome(wid(1), original, clamped, SettleStatus::Clamped));
    assert!(c.measure_frame(
        wid(1),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(outcome(wid(1), original, clamped, SettleStatus::Clamped))
    ));
    c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 1));
    c.forget(wid(1));
    let late = outcome(wid(1), midpoint, midpoint, SettleStatus::Applied);
    assert!(!c.accepts_outcome(late));
    c.settle(late);
    assert!(c.reconcile(&[], &none(), at(t0, 2)).corrections.is_empty());
}

#[test]
fn a_replaced_plan_rejects_its_in_flight_measurement() {
    let t0 = Instant::now();
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let clamped = rect(0, 0, 520, 100);
    let replacement = rect(0, 0, 1000, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), original)]);
    c.reconcile(&[seen(wid(1), clamped)], &none(), t0);
    c.settle(outcome(wid(1), original, clamped, SettleStatus::Clamped));
    assert!(c.measure_frame(
        wid(1),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(outcome(wid(1), original, clamped, SettleStatus::Clamped))
    ));
    c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 1));
    c.plan_frames(&[place(wid(1), replacement)]);
    let late = outcome(wid(1), midpoint, midpoint, SettleStatus::Applied);
    assert!(!c.accepts_outcome(late));
    c.settle(late);
    assert_eq!(
        c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 2))
            .corrections,
        vec![request(wid(1), replacement)]
    );
}

fn accepted_measurement(c: &mut LayoutConciliator, t0: Instant) {
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let clamped = rect(0, 0, 520, 100);
    c.plan_frames(&[place(wid(1), original)]);
    assert_eq!(
        c.reconcile(&[seen(wid(1), clamped)], &none(), t0)
            .corrections,
        vec![request(wid(1), original)]
    );
    c.settle(outcome(wid(1), original, clamped, SettleStatus::Clamped));
    assert!(c.measure_frame(
        wid(1),
        original,
        midpoint,
        MeasurementPurpose::ConfirmLimit(outcome(wid(1), original, clamped, SettleStatus::Clamped))
    ));
    assert_eq!(
        c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 1))
            .corrections,
        vec![request(wid(1), midpoint)]
    );
    c.settle(outcome(wid(1), midpoint, midpoint, SettleStatus::Applied));
}

#[test]
fn an_accepted_measurement_restores_once_then_respects_a_refusal() {
    let t0 = Instant::now();
    let mut c = conciliator();
    accepted_measurement(&mut c, t0);
    let original = rect(0, 0, 900, 100);
    let midpoint = rect(0, 0, 710, 100);
    let seen = [seen(wid(1), midpoint)];
    assert_eq!(
        c.reconcile(&seen, &none(), at(t0, 2)).corrections,
        vec![request(wid(1), original)]
    );
    c.settle(outcome(wid(1), original, midpoint, SettleStatus::Rejected));
    assert!(
        c.reconcile(&seen, &none(), at(t0, 1000))
            .corrections
            .is_empty()
    );
}

#[test]
fn dragging_after_an_accepted_measurement_prevents_restoration() {
    let t0 = Instant::now();
    let mut c = conciliator();
    accepted_measurement(&mut c, t0);
    let held = [wid(1)].into_iter().collect();
    assert!(
        c.reconcile(&[seen(wid(1), rect(0, 0, 710, 100))], &held, at(t0, 2))
            .corrections
            .is_empty()
    );
}

#[test]
fn a_changed_plan_after_a_measurement_replaces_the_old_restore() {
    let t0 = Instant::now();
    let mut c = conciliator();
    accepted_measurement(&mut c, t0);
    let new_plan = rect(0, 0, 1000, 100);
    c.plan_frames(&[place(wid(1), new_plan)]);
    assert_eq!(
        c.reconcile(&[seen(wid(1), rect(0, 0, 710, 100))], &none(), at(t0, 2))
            .corrections,
        vec![request(wid(1), new_plan)]
    );
}

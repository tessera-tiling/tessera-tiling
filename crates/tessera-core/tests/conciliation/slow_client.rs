// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};

use tessera_core::conciliation::*;

use super::common::*;
use crate::conciliation::rects::rect;

/// Counts the frame requests among a tick's corrections.
fn requests(r: &Reconciliation) -> usize {
    r.corrections
        .iter()
        .filter(|correction| matches!(correction, Correction::RequestFrame { .. }))
        .count()
}

#[test]
fn a_client_that_snaps_back_every_tick_spends_one_budget() {
    let t0 = Instant::now();
    let order = rect(0, 0, 100, 100);
    let wrong = [seen(wid(1), rect(0, 0, 80, 100))];
    let right = [seen(wid(1), order)];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), order)]);

    // The window manager puts the window in place, the client snaps it back
    // 16 ms later, 50 times over.
    let mut sent = 0;
    let mut last = Reconciliation::default();
    for cycle in 0..50u64 {
        last = c.reconcile(&wrong, &none(), at(t0, cycle * 32));
        sent += requests(&last);
        let r = c.reconcile(&right, &none(), at(t0, cycle * 32 + 16));
        assert_silent(&r);
    }

    assert_eq!(sent, 2, "the same budget as a window that never arrives");
    assert_eq!(
        last.divergences,
        vec![exhausted(mismatch(wid(1), order, rect(0, 0, 80, 100), 2))]
    );

    // A window that then stays in place for the settle timeout is an order
    // that is satisfied again: the next displacement gets a fresh budget.
    assert_silent(&c.reconcile(&right, &none(), at(t0, 2000)));
    let r = c.reconcile(&wrong, &none(), at(t0, 2500));
    assert_eq!(r.corrections, vec![request(wid(1), order)]);
    assert_eq!(
        r.divergences,
        vec![mismatch(wid(1), order, rect(0, 0, 80, 100), 1)]
    );
}

#[test]
fn a_client_that_snaps_back_after_the_timeout_is_corrected_at_a_bounded_rate() {
    let t0 = Instant::now();
    let order = rect(0, 0, 100, 100);
    let wrong = [seen(wid(1), rect(0, 0, 80, 100))];
    let right = [seen(wid(1), order)];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), order)]);

    // In place for exactly `settle_timeout` before each snap-back.
    let mut sent = 0;
    let mut now = 0;
    for cycle in 0..50 {
        let r = c.reconcile(&wrong, &none(), at(t0, now));
        sent += requests(&r);
        assert!(
            r.divergences.iter().all(|divergence| !divergence.exhausted),
            "cycle {cycle}"
        );
        assert_silent(&c.reconcile(&right, &none(), at(t0, now + 16)));
        now += 16 + 500;
    }

    assert_eq!(sent, 50, "every snap-back after the timeout is corrected");
    assert!(
        sent as u64 * 1000 / now <= 2,
        "at most 2 requests per second"
    );
}

#[test]
fn a_displacement_before_the_settle_timeout_spends_the_same_budget() {
    let t0 = Instant::now();
    let order = rect(0, 0, 100, 100);
    let wrong = [seen(wid(1), rect(0, 0, 80, 100))];
    let right = [seen(wid(1), order)];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), order)]);
    assert_eq!(
        c.reconcile(&wrong, &none(), t0).corrections,
        vec![request(wid(1), order)]
    );
    assert_silent(&c.reconcile(&right, &none(), at(t0, 100)));

    // In place for 499 ms: the second request of the same budget.
    let r = c.reconcile(&wrong, &none(), at(t0, 599));
    assert_eq!(r.corrections, vec![request(wid(1), order)]);
    assert_eq!(
        r.divergences,
        vec![mismatch(wid(1), order, rect(0, 0, 80, 100), 2)]
    );
    assert_silent(&c.reconcile(&right, &none(), at(t0, 700)));

    // In place for 499 ms again: the budget is spent.
    let r = c.reconcile(&wrong, &none(), at(t0, 1199));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(
        r.divergences,
        vec![exhausted(mismatch(wid(1), order, rect(0, 0, 80, 100), 2))]
    );
}

#[test]
fn a_displacement_after_the_settle_timeout_gets_a_fresh_budget() {
    let t0 = Instant::now();
    let order = rect(0, 0, 100, 100);
    let wrong = [seen(wid(1), rect(0, 0, 80, 100))];
    let right = [seen(wid(1), order)];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), order)]);
    c.reconcile(&wrong, &none(), t0);
    c.reconcile(&wrong, &none(), at(t0, 500));
    assert_silent(&c.reconcile(&right, &none(), at(t0, 600)));

    // In place for exactly 500 ms: the displacement is a new event.
    let r = c.reconcile(&wrong, &none(), at(t0, 1100));
    assert_eq!(r.corrections, vec![request(wid(1), order)]);
    assert_eq!(
        r.divergences,
        vec![mismatch(wid(1), order, rect(0, 0, 80, 100), 1)]
    );
}

#[test]
fn a_clamped_window_dragged_away_again_and_again_is_corrected_each_time() {
    let t0 = Instant::now();
    let order = rect(0, 0, 100, 100);
    let clamped_to = rect(0, 0, 80, 100);
    let clamped = outcome(wid(1), order, clamped_to, SettleStatus::Clamped);
    let dragged = [seen(wid(1), rect(300, 0, 50, 100))];
    let in_place = [seen(wid(1), clamped_to)];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), order)]);

    let mut sent = 0;
    let mut now = 0;
    for drag in 0..=6 {
        let r = c.reconcile(&dragged, &none(), at(t0, now));
        assert!(
            r.divergences.iter().all(|divergence| !divergence.exhausted),
            "drag {drag}"
        );
        assert_eq!(r.corrections, vec![request(wid(1), order)], "drag {drag}");
        sent += requests(&r);
        c.settle(clamped);

        // Ticks every 100 ms while the window rests at the clamped frame, for
        // exactly the settle timeout before the next drag.
        for _ in 0..=5 {
            now += 100;
            let r = c.reconcile(&in_place, &none(), at(t0, now));
            assert_silent(&r);
            assert_eq!(r.explained, vec![clamped], "drag {drag} at {now} ms");
        }
    }

    assert_eq!(sent, 7);
}

#[test]
fn sparse_ticks_refill_the_budget_at_the_next_divergence() {
    let t0 = Instant::now();
    let order = rect(0, 0, 100, 100);
    let displaced = [seen(wid(1), rect(300, 0, 50, 100))];
    let in_place = [seen(wid(1), order)];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), order)]);

    // The idle loop ticks about once a second, and the user displaces the
    // window five times, 10 s apart. Each displacement is seen by a tick that
    // follows a single satisfied tick, so only the next divergence can tell
    // that the order was stable.
    let mut sent = requests(&c.reconcile(&displaced, &none(), t0));
    for step in 1..=5u64 {
        let base = step * 10_000;
        assert_silent(&c.reconcile(&in_place, &none(), at(t0, base - 9_000)));
        let r = c.reconcile(&displaced, &none(), at(t0, base));
        assert_eq!(r.corrections, vec![request(wid(1), order)], "step {step}");
        assert_eq!(
            r.divergences,
            vec![mismatch(wid(1), order, rect(300, 0, 50, 100), 1)],
            "step {step}"
        );
        sent += requests(&r);
    }

    assert_eq!(sent, 6);
}

#[test]
fn a_zero_attempt_policy_only_reports() {
    let t0 = Instant::now();
    let mut c = LayoutConciliator::new(RetryPolicy {
        max_attempts: 0,
        settle_timeout: Duration::from_millis(500),
    });
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.order(wid(2), StateOrder::Iconify);
    c.order(wid(3), StateOrder::Workspace(ws(2)));
    let observed = [
        seen(wid(1), rect(0, 0, 80, 100)),
        seen(wid(2), rect(0, 0, 100, 100)),
        on(wid(3), ws(0)),
    ];

    for millis in [0, 600, 5000] {
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_eq!(r.corrections, vec![], "at {millis} ms");
        assert_eq!(r.pending, vec![], "at {millis} ms");
        assert_eq!(
            r.divergences
                .iter()
                .map(|d| d.exhausted)
                .collect::<Vec<_>>(),
            vec![true, true, true]
        );
        assert_eq!(
            r.divergences.iter().map(|d| d.attempts).collect::<Vec<_>>(),
            vec![0, 0, 0]
        );
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Instant;

use tessera_core::conciliation::*;

use super::common::*;
use crate::conciliation::rects::rect;
use crate::conciliation::seams::*;

/// Orders workspace 2 for window 1 and spends the whole budget while the
/// window sits on workspace 3 (1 s in).
fn given_up_on_workspace(t0: Instant) -> LayoutConciliator {
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    let observed = [on(wid(1), ws(3))];
    c.reconcile(&observed, &none(), t0);
    c.reconcile(&observed, &none(), at(t0, 500));
    let r = c.reconcile(&observed, &none(), at(t0, 1000));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.divergences, vec![exhausted(wrong_workspace(2, 3, 2))]);
    c
}

#[test]
fn an_exhausted_workspace_order_adopts_a_later_user_move() {
    let t0 = Instant::now();
    let mut c = given_up_on_workspace(t0);

    // Still given up while nothing changes: the record is durable.
    let r = c.reconcile(&[on(wid(1), ws(3))], &none(), at(t0, 1500));
    assert_eq!(r.corrections, vec![]);
    assert_eq!(r.divergences, vec![exhausted(wrong_workspace(2, 3, 2))]);

    // The user takes the window to workspace 4: that is what they want now.
    for millis in [2000, 2500, 5000] {
        let r = c.reconcile(&[on(wid(1), ws(4))], &none(), at(t0, millis));
        assert_silent(&r);
        assert!(r.converged(), "at {millis} ms");
    }
    // The order is gone, so coming back to workspace 3 is not reported either.
    assert_silent(&c.reconcile(&[on(wid(1), ws(3))], &none(), at(t0, 6000)));
}

#[test]
fn an_exhausted_workspace_order_ends_when_the_user_moves_the_window_there() {
    let t0 = Instant::now();
    let mut c = given_up_on_workspace(t0);

    let r = c.reconcile(&[on(wid(1), ws(2))], &none(), at(t0, 2000));
    assert_silent(&r);
    assert!(r.converged());

    // Satisfied orders are dropped: a later move away stands.
    assert_silent(&c.reconcile(&[on(wid(1), ws(3))], &none(), at(t0, 2500)));
}

#[test]
fn a_new_workspace_target_after_giving_up_starts_a_fresh_budget() {
    let t0 = Instant::now();
    let mut c = given_up_on_workspace(t0);

    c.order(wid(1), StateOrder::Workspace(ws(1)));
    let r = c.reconcile(&[on(wid(1), ws(3))], &none(), at(t0, 1100));

    assert_eq!(
        r.corrections,
        vec![Correction::MoveToWorkspace {
            window: wid(1),
            workspace: ws(1),
            movement: None,
        }]
    );
    assert_eq!(r.divergences, vec![wrong_workspace(1, 3, 1)]);
}

#[test]
fn an_exhausted_iconify_order_stays_reported_until_the_user_iconifies_the_window() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Iconify);
    let observed = [seen(wid(1), rect(0, 0, 100, 100))];
    let still_mapped = Divergence {
        window: wid(1),
        kind: DivergenceKind::StillMapped,
        attempts: 2,
        exhausted: true,
    };
    c.reconcile(&observed, &none(), t0);
    c.reconcile(&observed, &none(), at(t0, 500));

    // A mapped window gives no other value to tell the user acted on it, so
    // the record stays until the window is iconified.
    for millis in [1000, 3000] {
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_eq!(r.corrections, vec![], "at {millis} ms");
        assert_eq!(r.divergences, vec![still_mapped], "at {millis} ms");
    }
    let r = c.reconcile(&[iconified(wid(1))], &none(), at(t0, 4000));
    assert_silent(&r);
    assert!(r.converged());

    // The user restores it from the taskbar: the order is gone.
    for millis in [4500, 6000] {
        assert_silent(&c.reconcile(&observed, &none(), at(t0, millis)));
    }
}

#[test]
fn a_window_missing_with_several_orders_is_reported_once() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.order(wid(1), StateOrder::Iconify);
    c.order(wid(1), StateOrder::Workspace(ws(1)));
    c.order(wid(2), StateOrder::Iconify);
    c.order(wid(2), StateOrder::Workspace(ws(1)));
    let missing = |window| Divergence {
        window,
        kind: DivergenceKind::Missing,
        attempts: 0,
        exhausted: false,
    };

    let r = c.reconcile(&[seen(wid(9), rect(0, 0, 100, 100))], &none(), t0);

    assert_eq!(r.divergences, vec![missing(wid(1)), missing(wid(2))]);
    assert_eq!(r.corrections, vec![]);
}

/// Ticks every 100 ms from `from` to `to` (exclusive) with `observed` and
/// returns the instants, in ms since `t0`, at which a frame was requested.
fn requests_while(
    c: &mut LayoutConciliator,
    observed: &[ObservedWindow],
    t0: Instant,
    from: u64,
    to: u64,
) -> Vec<u64> {
    (from..to)
        .step_by(100)
        .filter(|&millis| {
            c.reconcile(observed, &none(), at(t0, millis))
                .corrections
                .iter()
                .any(|correction| matches!(correction, Correction::RequestFrame { .. }))
        })
        .collect()
}

#[test]
fn position_only_displacement_is_not_requested_again_after_give_up() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let target = rect(0, 0, 100, 100);
    c.plan_frames(&[place(wid(1), target)]);
    // A panel keeps the window 24 px lower, whatever is asked.
    let observed = [seen(wid(1), rect(0, 24, 100, 100))];

    let sent = requests_while(&mut c, &observed, t0, 0, 40_000);

    // One round, then one re-arm after the cooldown, then quiet.
    assert_eq!(sent, vec![0, 500, 3000, 3500]);
    let r = c.reconcile(&observed, &none(), at(t0, 40_000));
    assert_silent(&r);
}

#[test]
fn one_pixel_offset_is_not_requested_again_after_give_up() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let target = rect(0, 0, 100, 100);
    let landed = rect(1, 0, 100, 100);
    c.plan_frames(&[place(wid(1), target)]);
    let observed = [seen(wid(1), landed)];

    let sent: Vec<u64> = (0..40_000)
        .step_by(100)
        .filter(|&millis| {
            let r = c.reconcile(&observed, &none(), at(t0, millis));
            let asked = !r.corrections.is_empty();
            if asked {
                // The window manager reports the request applied; the
                // window lands one pixel off.
                c.settle(outcome(wid(1), target, landed, SettleStatus::Applied));
            }
            asked
        })
        .collect();

    // An answer that does not explain the window makes the retry due at once.
    assert_eq!(sent, vec![0, 100, 2200, 2300]);
}

#[test]
fn new_observation_after_give_up_rearms_the_order() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let target = rect(0, 0, 100, 100);
    c.plan_frames(&[place(wid(1), target)]);
    requests_while(
        &mut c,
        &[seen(wid(1), rect(0, 24, 100, 100))],
        t0,
        0,
        40_000,
    );

    // The user moves the window: a new observation, so a fresh budget.
    let moved = rect(300, 200, 100, 100);
    let r = c.reconcile(&[seen(wid(1), moved)], &none(), at(t0, 40_000));

    assert_eq!(r.corrections, vec![request(wid(1), target)]);
    assert_eq!(r.divergences, vec![mismatch(wid(1), target, moved, 1)]);
}

#[test]
fn new_target_after_give_up_is_requested() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    let observed = [seen(wid(1), rect(0, 24, 100, 100))];
    requests_while(&mut c, &observed, t0, 0, 40_000);

    let relaid = rect(0, 0, 200, 100);
    c.plan_frames(&[place(wid(1), relaid)]);
    let r = c.reconcile(&observed, &none(), at(t0, 40_000));

    assert_eq!(r.corrections, vec![request(wid(1), relaid)]);
}

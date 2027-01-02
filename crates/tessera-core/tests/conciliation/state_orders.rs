// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Instant;

use tessera_core::conciliation::*;

use super::common::*;
use crate::conciliation::rects::rect;
use crate::conciliation::seams::*;

#[test]
fn an_iconify_order_still_mapped_is_retried_then_reported() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Iconify);
    let observed = [seen(wid(1), rect(0, 0, 100, 100))];
    let still_mapped = |attempts| Divergence {
        window: wid(1),
        kind: DivergenceKind::StillMapped,
        attempts,
        exhausted: false,
    };

    let r = c.reconcile(&observed, &none(), t0);
    assert_eq!(r.corrections, vec![Correction::Iconify { window: wid(1) }]);
    assert_eq!(r.divergences, vec![still_mapped(1)]);
    assert_eq!(
        c.reconcile(&observed, &none(), at(t0, 100)).pending,
        vec![wid(1)]
    );
    let r = c.reconcile(&observed, &none(), at(t0, 500));
    assert_eq!(r.corrections, vec![Correction::Iconify { window: wid(1) }]);
    assert_eq!(r.divergences, vec![still_mapped(2)]);

    for millis in [1000, 3000] {
        c.order(wid(1), StateOrder::Iconify);
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_eq!(r.corrections, vec![], "at {millis} ms");
        assert_eq!(r.divergences, vec![exhausted(still_mapped(2))]);
    }
}

#[test]
fn a_satisfied_iconify_order_is_cleared() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Iconify);
    let r = c.reconcile(&[seen(wid(1), rect(0, 0, 100, 100))], &none(), t0);
    assert_eq!(r.corrections, vec![Correction::Iconify { window: wid(1) }]);

    let r = c.reconcile(&[iconified(wid(1))], &none(), at(t0, 100));
    assert_silent(&r);
    assert!(r.converged());

    // The user restores it from the taskbar.
    for millis in [200, 700, 5000] {
        let r = c.reconcile(
            &[seen(wid(1), rect(0, 0, 100, 100))],
            &none(),
            at(t0, millis),
        );
        assert_silent(&r);
        assert!(r.converged(), "at {millis} ms");
    }
}

#[test]
fn a_workspace_order_not_observed_is_retried_then_reported() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    let observed = [on(wid(1), ws(0))];
    let wrong = |attempts| Divergence {
        window: wid(1),
        kind: DivergenceKind::WrongWorkspace {
            expected: ws(2),
            observed: ws(0),
        },
        attempts,
        exhausted: false,
    };
    let move_it = Correction::MoveToWorkspace {
        window: wid(1),
        workspace: ws(2),
        movement: None,
    };

    let r = c.reconcile(&observed, &none(), t0);
    assert_eq!(r.corrections, vec![move_it.clone()]);
    assert_eq!(r.divergences, vec![wrong(1)]);
    assert_eq!(
        c.reconcile(&observed, &none(), at(t0, 100)).pending,
        vec![wid(1)]
    );
    let r = c.reconcile(&observed, &none(), at(t0, 500));
    assert_eq!(r.corrections, vec![move_it.clone()]);
    assert_eq!(r.divergences, vec![wrong(2)]);

    for millis in [1000, 3000] {
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_eq!(r.corrections, vec![], "at {millis} ms");
        assert_eq!(r.divergences, vec![exhausted(wrong(2))]);
    }
}

#[test]
fn a_satisfied_workspace_order_lets_later_user_moves_stand() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    let r = c.reconcile(&[on(wid(1), ws(0))], &none(), t0);
    assert_eq!(
        r.corrections,
        vec![Correction::MoveToWorkspace {
            window: wid(1),
            workspace: ws(2),
            movement: None,
        }]
    );

    let r = c.reconcile(&[on(wid(1), ws(2))], &none(), at(t0, 100));
    assert_silent(&r);
    assert!(r.converged());

    // The user takes it to another workspace after it arrived.
    for millis in [200, 700, 5000] {
        let r = c.reconcile(&[on(wid(1), ws(3))], &none(), at(t0, millis));
        assert_silent(&r);
        assert!(r.converged(), "at {millis} ms");
    }
}

#[test]
fn an_order_for_an_absent_window_is_missing_without_correction() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.order(wid(2), StateOrder::Iconify);
    c.order(wid(3), StateOrder::Workspace(ws(1)));
    let missing = |window| Divergence {
        window,
        kind: DivergenceKind::Missing,
        attempts: 0,
        exhausted: false,
    };

    for millis in [0, 600, 5000] {
        let r = c.reconcile(
            &[seen(wid(9), rect(0, 0, 100, 100))],
            &none(),
            at(t0, millis),
        );
        assert_eq!(r.corrections, vec![], "at {millis} ms");
        assert_eq!(
            r.divergences,
            vec![missing(wid(1)), missing(wid(2)), missing(wid(3))]
        );
        assert_eq!(r.pending, vec![]);
        assert!(!r.converged());
    }
}

#[test]
fn forget_removes_every_order() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    c.order(wid(1), StateOrder::Iconify);
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    assert_eq!(c.reconcile(&observed, &none(), t0).corrections.len(), 3);
    c.settle(outcome(
        wid(1),
        rect(0, 0, 100, 100),
        rect(0, 0, 80, 100),
        SettleStatus::Clamped,
    ));

    c.forget(wid(1));

    for millis in [10, 600, 5000] {
        let r = c.reconcile(&observed, &none(), at(t0, millis));
        assert_silent(&r);
        assert_eq!(r.explained, vec![]);
    }
    assert_silent(&c.reconcile(&[], &none(), at(t0, 6000)));

    // The id comes back for a new window: the old outcome explains nothing.
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    let r = c.reconcile(&observed, &none(), at(t0, 7000));
    assert_eq!(r.explained, vec![]);
    assert_eq!(r.corrections, vec![request(wid(1), rect(0, 0, 100, 100))]);
    assert_eq!(
        r.divergences,
        vec![mismatch(
            wid(1),
            rect(0, 0, 100, 100),
            rect(0, 0, 80, 100),
            1
        )]
    );
}

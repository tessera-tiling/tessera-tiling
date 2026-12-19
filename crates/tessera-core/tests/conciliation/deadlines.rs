// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Instant;

use tessera_core::conciliation::*;

use super::common::*;
use crate::conciliation::rects::rect;

/// The loop sleeps until the earliest outstanding request is due: a
/// request out has a deadline one settle timeout after it was sent, a
/// satisfied order has none, and a held window's wait stops with it.
#[test]
fn the_next_deadline_is_the_earliest_outstanding_request() {
    let start = Instant::now();
    let mut conciliator = conciliator();
    assert_eq!(conciliator.next_deadline(), None);

    conciliator.plan_frames(&[
        place(wid(1), rect(0, 0, 100, 100)),
        place(wid(2), rect(200, 0, 100, 100)),
    ]);
    let observed = [
        seen(wid(1), rect(5, 0, 100, 100)),
        seen(wid(2), rect(200, 0, 100, 100)),
    ];
    let first = conciliator.reconcile(&observed, &none(), start);
    assert_eq!(first.corrections, [request(wid(1), rect(0, 0, 100, 100))]);
    assert_eq!(conciliator.next_deadline(), Some(at(start, 500)));

    // Window 2 is displaced later: its request is due later than window 1's.
    let observed = [
        seen(wid(1), rect(5, 0, 100, 100)),
        seen(wid(2), rect(205, 0, 100, 100)),
    ];
    conciliator.reconcile(&observed, &none(), at(start, 100));
    assert_eq!(conciliator.next_deadline(), Some(at(start, 500)));

    // A drag holds window 1: only window 2's request is awaited.
    conciliator.reconcile(&observed, &held(wid(1)), at(start, 200));
    assert_eq!(conciliator.next_deadline(), Some(at(start, 600)));

    // Both satisfied: nothing is awaited.
    let observed = [
        seen(wid(1), rect(0, 0, 100, 100)),
        seen(wid(2), rect(200, 0, 100, 100)),
    ];
    conciliator.reconcile(&observed, &none(), at(start, 300));
    assert_eq!(conciliator.next_deadline(), None);
}

/// A deadline is the instant a request is judged. A frame order given up on
/// has no request left to judge: its only deadline is the end of its cooldown,
/// which is in the future, so it never hides a real one behind it.
#[test]
fn a_given_up_order_leaves_only_its_cooldown_behind() {
    let start = Instant::now();
    let (wanted, displaced) = (rect(0, 0, 100, 100), rect(5, 0, 100, 100));
    let mut conciliator = conciliator();
    conciliator.plan_frames(&[place(wid(1), wanted), place(wid(2), rect(200, 0, 100, 100))]);
    let observed = [
        seen(wid(1), displaced),
        seen(wid(2), rect(200, 0, 100, 100)),
    ];
    conciliator.reconcile(&observed, &none(), start);
    conciliator.reconcile(&observed, &none(), at(start, 500));

    // The second request's time ran out: the budget is spent.
    let given_up = conciliator.reconcile(&observed, &none(), at(start, 1000));
    assert_eq!(
        given_up.divergences,
        [exhausted(mismatch(wid(1), wanted, displaced, 2))]
    );
    assert_eq!(conciliator.next_deadline(), Some(at(start, 3000)));

    // Window 2 is displaced later: its request is awaited first.
    let observed = [
        seen(wid(1), displaced),
        seen(wid(2), rect(205, 0, 100, 100)),
    ];
    conciliator.reconcile(&observed, &none(), at(start, 1100));
    assert_eq!(conciliator.next_deadline(), Some(at(start, 1600)));
}

/// The same for an answered order: a clamp that explains the window ends the
/// wait, so the deadline of the request it answers is not awaited.
#[test]
fn an_explained_order_leaves_no_deadline_behind() {
    let start = Instant::now();
    let (wanted, clamped) = (rect(0, 0, 100, 100), rect(0, 0, 80, 100));
    let mut conciliator = conciliator();
    conciliator.plan_frames(&[place(wid(1), wanted), place(wid(2), rect(100, 0, 100, 100))]);
    let observed = [seen(wid(1), clamped), seen(wid(2), rect(100, 0, 100, 100))];
    conciliator.reconcile(&observed, &none(), start);
    let answer = outcome(wid(1), wanted, clamped, SettleStatus::Clamped);
    conciliator.settle(answer);

    // Judged after the request's time ran out.
    let explained = conciliator.reconcile(&observed, &none(), at(start, 600));
    assert_eq!(explained.explained, [answer]);
    assert_eq!(conciliator.next_deadline(), None);

    // Window 2 is displaced later: its request is the only one awaited.
    let observed = [seen(wid(1), clamped), seen(wid(2), rect(105, 0, 100, 100))];
    conciliator.reconcile(&observed, &none(), at(start, 700));
    assert_eq!(conciliator.next_deadline(), Some(at(start, 1200)));
}

/// Giving up ends the wait, not the request: the answer to the request that
/// was sent still explains the window when it arrives after the verdict (the
/// app learns an answer that came after its inventory read one tick later).
#[test]
fn a_late_answer_after_give_up_still_explains_the_window() {
    let start = Instant::now();
    let (wanted, clamped) = (rect(0, 0, 100, 100), rect(0, 0, 80, 100));
    let mut conciliator = conciliator();
    conciliator.plan_frames(&[place(wid(1), wanted)]);
    let observed = [seen(wid(1), clamped)];
    conciliator.reconcile(&observed, &none(), start);
    conciliator.reconcile(&observed, &none(), at(start, 500));
    let given_up = conciliator.reconcile(&observed, &none(), at(start, 1000));
    assert_eq!(
        given_up.divergences,
        [exhausted(mismatch(wid(1), wanted, clamped, 2))]
    );

    let answer = outcome(wid(1), wanted, clamped, SettleStatus::Clamped);
    conciliator.settle(answer);
    let r = conciliator.reconcile(&observed, &none(), at(start, 1010));

    assert_eq!(r.explained, [answer]);
    assert_eq!(r.divergences, vec![]);
}

// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};

use tessera_core::conciliation::*;
use tessera_core::geometry::Rect;
use tessera_core::layout::Placement;

use super::common::*;
use crate::conciliation::rects::rect;

/// Report-only mode sends nothing, so no answer belongs to any order: the
/// verdict on an order never sent must not make it take one.
#[test]
fn a_zero_attempt_policy_takes_no_answers() {
    let start = Instant::now();
    let (wanted, clamped) = (rect(0, 0, 100, 100), rect(0, 0, 80, 100));
    let mut conciliator = LayoutConciliator::new(RetryPolicy {
        max_attempts: 0,
        settle_timeout: Duration::from_millis(500),
    });
    conciliator.plan_frames(&[place(wid(1), wanted)]);
    let observed = [seen(wid(1), clamped)];
    conciliator.reconcile(&observed, &none(), start);

    conciliator.settle(outcome(wid(1), wanted, clamped, SettleStatus::Clamped));
    let r = conciliator.reconcile(&observed, &none(), at(start, 10));

    assert_eq!(r.explained, vec![]);
    assert_eq!(
        r.divergences,
        [exhausted(mismatch(wid(1), wanted, clamped, 0))]
    );
}

/// An answer belongs to a request: an outcome for an order nothing was sent
/// for cannot explain the window away, so the first send still happens.
#[test]
fn an_outcome_for_a_request_never_sent_is_ignored() {
    let t0 = Instant::now();
    let (wanted, clamped) = (rect(0, 0, 100, 100), rect(0, 0, 80, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);

    c.settle(outcome(wid(1), wanted, clamped, SettleStatus::Clamped));
    let r = c.reconcile(&[seen(wid(1), clamped)], &none(), t0);

    assert_eq!(r.explained, vec![]);
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
    assert_eq!(r.divergences, vec![mismatch(wid(1), wanted, clamped, 1)]);
}

/// The same once the observation satisfied the order: nothing is out, so a
/// late answer has no request to belong to.
#[test]
fn an_outcome_after_the_order_was_satisfied_is_ignored() {
    let t0 = Instant::now();
    let (wanted, clamped) = (rect(0, 0, 100, 100), rect(0, 0, 80, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    let first = c.reconcile(&[seen(wid(1), clamped)], &none(), t0);
    assert_eq!(first.corrections, vec![request(wid(1), wanted)]);
    assert_silent(&c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 10)));

    c.settle(outcome(wid(1), wanted, clamped, SettleStatus::Clamped));
    let r = c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 20));

    assert_eq!(r.explained, vec![]);
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
}

#[test]
fn a_dragged_windows_late_answer_cannot_teach_a_floor() {
    let t0 = Instant::now();
    let old = rect(0, 0, 300, 100);
    let next = rect(0, 0, 400, 100);
    let observed = rect(0, 0, 500, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), old)]);
    c.reconcile(&[seen(wid(1), observed)], &none(), t0);
    c.forget_drag(wid(1));
    assert!(!c.accepts_outcome(outcome(wid(1), old, observed, SettleStatus::Clamped)));
    c.plan_frames(&[place(wid(1), next)]);
    c.reconcile(&[seen(wid(1), observed)], &none(), at(t0, 10));
    assert!(!c.accepts_outcome(outcome(wid(1), old, observed, SettleStatus::Clamped)));
    assert!(c.accepts_outcome(outcome(wid(1), next, observed, SettleStatus::Clamped)));
    assert_eq!(
        c.settle(outcome(wid(1), next, observed, SettleStatus::Clamped))
            .floor(),
        Some(tessera_core::overflow::LearnedMinimum {
            width: 500,
            height: 0
        })
    );
}

#[test]
fn superseded_neighbour_refusal_teaches_nothing_but_newest_refusal_teaches() {
    let now = Instant::now();
    let mut c = conciliator();
    let window = wid(2);
    let observed = rect(0, 0, 980, 800);
    let old = rect(0, 0, 990, 800);
    let current = rect(0, 0, 1000, 800);
    let next = rect(0, 0, 1010, 800);
    c.plan_frames(&[place(window, old)]);
    assert_eq!(
        c.reconcile(&[seen(window, observed)], &none(), now)
            .corrections,
        vec![request(window, old)]
    );
    c.plan_frames(&[place(window, current)]);
    assert_eq!(
        c.reconcile(&[seen(window, observed)], &none(), at(now, 1))
            .corrections,
        vec![request(window, current)]
    );
    assert_eq!(
        c.settle(outcome(window, old, observed, SettleStatus::Rejected)),
        Verdict::Nothing
    );
    c.plan_frames(&[place(window, next)]);
    assert_eq!(
        c.reconcile(&[seen(window, observed)], &none(), at(now, 2))
            .corrections,
        vec![request(window, next)]
    );
    let too_large = rect(0, 0, 1050, 800);
    assert_eq!(
        c.settle(outcome(window, next, too_large, SettleStatus::Clamped))
            .floor(),
        Some(tessera_core::overflow::LearnedMinimum {
            width: 1050,
            height: 0
        })
    );
}

#[test]
fn an_untracked_refusal_is_ignored_and_a_rounded_answer_matches_its_request() {
    let mut c = conciliator();
    let window = wid(2);
    let requested = rect(0, 0, 1000, 800);
    let larger = rect(0, 0, 1010, 800);
    assert_eq!(
        c.settle(outcome(window, requested, larger, SettleStatus::Clamped)),
        Verdict::Nothing
    );
    c.plan_frames(&[place(window, requested)]);
    c.reconcile(
        &[seen(window, rect(0, 0, 980, 800))],
        &none(),
        Instant::now(),
    );
    let rounded = rect(0, 0, 997, 800);
    assert!(c.accepts_outcome(outcome(window, requested, rounded, SettleStatus::Clamped)));
}

#[test]
fn closing_a_window_removes_its_sent_order_identity() {
    let now = Instant::now();
    let window = wid(9);
    let requested = rect(0, 0, 100, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(window, requested)]);
    c.reconcile(&[seen(window, rect(0, 0, 80, 100))], &none(), now);
    c.forget(window);
    assert!(!c.accepts_outcome(outcome(
        window,
        requested,
        rect(0, 0, 120, 100),
        SettleStatus::Clamped
    )));
}

#[test]
fn backend_reset_rejects_old_and_accepts_new_frame_answers() {
    let now = Instant::now();
    let window = wid(10);
    let old = rect(0, 0, 100, 100);
    let new = rect(0, 0, 120, 100);
    let observed = seen(window, rect(0, 0, 80, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(window, old)]);
    c.reconcile(&[observed], &none(), now);
    c.reset_sent();
    assert!(!c.accepts_outcome(outcome(
        window,
        old,
        rect(0, 0, 120, 100),
        SettleStatus::Clamped
    )));
    c.plan_frames(&[place(window, new)]);
    assert_eq!(
        c.reconcile(&[observed], &none(), at(now, 1)).corrections,
        vec![request(window, new)]
    );
    assert!(c.accepts_outcome(outcome(
        window,
        new,
        rect(0, 0, 140, 100),
        SettleStatus::Clamped
    )));
}

/// A request a drag paused is still out, so its answer counts.
#[test]
fn an_outcome_for_a_request_paused_by_a_drag_is_kept() {
    let t0 = Instant::now();
    let (wanted, clamped) = (rect(0, 0, 100, 100), rect(0, 0, 80, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), clamped)], &none(), t0);
    c.reconcile(&[seen(wid(1), clamped)], &held(wid(1)), at(t0, 10));

    let answer = outcome(wid(1), wanted, clamped, SettleStatus::Clamped);
    c.settle(answer);
    let r = c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 20));

    assert_eq!(r.explained, vec![answer]);
    assert_eq!(r.corrections, vec![]);
}

/// A clamp that explained a window stops explaining it once the window was
/// placed exactly: the user dragging it back to the clamped frame is a new
/// displacement, corrected like any other.
#[test]
fn an_outcome_does_not_explain_a_displacement_after_the_order_was_satisfied() {
    let t0 = Instant::now();
    let (wanted, clamped) = (rect(0, 0, 100, 100), rect(0, 0, 80, 100));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), t0);
    let answer = outcome(wid(1), wanted, clamped, SettleStatus::Clamped);
    c.settle(answer);
    let explained = c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 10));
    assert_eq!(explained.explained, vec![answer]);

    assert_silent(&c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 20)));

    let r = c.reconcile(&[seen(wid(1), clamped)], &none(), at(t0, 30));
    assert_eq!(r.explained, vec![]);
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);
}

/// `attempts` counts the requests of one order. A missing window is reported
/// once whatever orders it has, and nothing is sent for it, so it reads 0
/// even when its orders already spent requests.
#[test]
fn a_missing_window_reports_no_attempts_even_after_requests_were_sent() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    let first = c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), t0);
    assert_eq!(first.divergences[0].attempts, 1);

    let r = c.reconcile(&[seen(wid(9), rect(0, 0, 100, 100))], &none(), at(t0, 10));

    assert_eq!(
        r.divergences,
        vec![Divergence {
            window: wid(1),
            kind: DivergenceKind::Missing,
            attempts: 0,
            exhausted: false,
        }]
    );
    assert_eq!(r.corrections, vec![]);
}

/// `order` and `reissue` take no frame, by type: this compiles only while they
/// take a `StateOrder`, which no frame converts to. A frame outside the plan
/// has its own call, whose order lasts until it is satisfied or given up.
#[test]
fn a_one_off_frame_has_its_own_call_and_ends_when_satisfied() {
    let t0 = Instant::now();
    let (wanted, elsewhere) = (rect(0, 0, 100, 100), rect(300, 0, 100, 100));
    let mut c = conciliator();
    c.order_frame(wid(1), wanted);
    let first = c.generation(wid(1), &Order::Frame(wanted));
    assert!(first.is_some());

    // Repeating it keeps the order and its budget.
    c.order_frame(wid(1), wanted);
    assert_eq!(c.generation(wid(1), &Order::Frame(wanted)), first);

    let r = c.reconcile(&[seen(wid(1), elsewhere)], &none(), t0);
    assert_eq!(r.corrections, vec![request(wid(1), wanted)]);

    // A plan that does not name the window keeps the order.
    c.plan_frames(&[]);
    assert!(c.generation(wid(1), &Order::Frame(wanted)).is_some());

    // Once the window shows it the order ends: a later move is adopted.
    c.reconcile(&[seen(wid(1), wanted)], &none(), at(t0, 100));
    assert_eq!(c.generation(wid(1), &Order::Frame(wanted)), None);
    assert_silent(&c.reconcile(&[seen(wid(1), elsewhere)], &none(), at(t0, 600)));
}

/// A plan issues its orders in placement order, so the same plan always gives
/// the same generations: nothing depends on a hash map's iteration order.
#[test]
fn a_plan_issues_its_orders_in_placement_order() {
    let placements: Vec<Placement> = (1..=32)
        .rev()
        .map(|n| place(wid(n), rect(n as i32, 0, 100, 100)))
        .collect();
    let mut c = conciliator();

    c.plan_frames(&placements);

    let generations: Vec<u64> = placements
        .iter()
        .map(|placement| {
            c.generation(placement.window, &Order::Frame(placement.frame))
                .expect("planned")
        })
        .collect();
    assert_eq!(generations, (1..=32).collect::<Vec<u64>>());
}

/// A frame order survives fullscreen without spending attempts or issuing
/// corrections while the window remains fullscreen.
#[test]
fn an_order_against_a_fullscreen_window_is_paused_and_spends_no_attempts() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let wanted = rect(0, 0, 100, 100);
    c.order_frame(wid(1), wanted);

    // Observation in system fullscreen (geometry differs from the request).
    let observed = [fullscreen(wid(1), rect(0, 0, 1920, 100))];
    let r = c.reconcile(&observed, &none(), t0);

    // Sends no correction and does not diverge or spend attempts.
    assert_silent(&r);
    assert_eq!(r.explained, vec![]);

    // Past the timeout, no attempt has been spent yet.
    let r2 = c.reconcile(&observed, &none(), at(t0, 600));
    assert_silent(&r2);

    // On leaving fullscreen, the stored order resumes at once if the frame diverges.
    let r3 = c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), at(t0, 700));
    assert_eq!(r3.corrections, vec![request(wid(1), wanted)]);
    assert_eq!(
        r3.divergences,
        vec![mismatch(wid(1), wanted, rect(300, 0, 50, 100), 1)]
    );
}

/// A clamp to LESS than requested (e.g. 941 -> 937 by client increments) ends
/// convergence and leaves slack in the layout. When the underlying causes (minimums or
/// learned increments) change, the conciliator must reopen convergence (`reopen`),
/// clearing the previous outcome and allowing a new attempt.
#[test]
fn a_clamp_to_less_reopens_convergence_when_cause_changes() {
    let t0 = Instant::now();
    let wanted = Rect::new(967, 579, 941, 489).unwrap();
    let clamped_to = Rect::new(967, 579, 937, 489).unwrap();
    let clamped = outcome(wid(3), wanted, clamped_to, SettleStatus::Clamped);

    let mut c = conciliator();
    c.plan_frames(&[place(wid(3), wanted)]);

    // 1st tick: initial divergence, emits a request
    let r1 = c.reconcile(&[seen(wid(3), clamped_to)], &none(), t0);
    assert_eq!(r1.corrections, vec![request(wid(3), wanted)]);

    // The window manager answers that it clamped (941 -> 937)
    c.settle(clamped);

    // 2nd tick: the clamp explains the observation, no correction is emitted and the outcome is recorded
    let r2 = c.reconcile(&[seen(wid(3), clamped_to)], &none(), at(t0, 50));
    assert_silent(&r2);
    assert_eq!(r2.explained, vec![clamped]);

    // Reopens when the cause changes (e.g. updated size constraints)
    c.reopen(wid(3), wanted);

    // 3rd tick after reopening: the previous outcome no longer explains it, so it diverges again
    let r3 = c.reconcile(&[seen(wid(3), clamped_to)], &none(), at(t0, 100));
    assert_eq!(r3.corrections, vec![request(wid(3), wanted)]);
    assert_eq!(
        r3.divergences,
        vec![mismatch(wid(3), wanted, clamped_to, 2)]
    );
}

/// A late `Applied` for an order that was already replaced must not reopen the
/// current one: reopening drops the in-flight request of the newer order, its
/// answer is then ignored and its budget is spent on a resend.
#[test]
fn a_late_applied_outcome_does_not_reopen_a_newer_order_in_flight() {
    let t0 = Instant::now();
    let old = Rect::new(0, 0, 941, 489).unwrap();
    let new = Rect::new(0, 0, 500, 489).unwrap();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(4), old)]);
    let r1 = c.reconcile(&[seen(wid(4), rect(0, 0, 10, 100))], &none(), t0);
    assert_eq!(r1.corrections, vec![request(wid(4), old)]);

    c.plan_frames(&[place(wid(4), new)]);
    let r2 = c.reconcile(&[seen(wid(4), rect(0, 0, 10, 100))], &none(), at(t0, 10));
    assert_eq!(r2.corrections, vec![request(wid(4), new)]);

    // The answer to the replaced order arrives late, and it applied a smaller frame.
    c.settle(outcome(wid(4), old, old, SettleStatus::Applied));
    c.reopen(wid(4), old);

    assert_eq!(c.next_deadline(), Some(at(t0, 510)));
}

/// A correction the gate holds back has no request in flight, so only the
/// conciliator's own retry wakes the tick that sends it once the window
/// ahead has left the space.
#[test]
fn a_held_correction_keeps_a_wakeup_sooner_than_any_request_deadline() {
    let t0 = Instant::now();
    let mut c = conciliator();
    // Window 1 shows it applies a request late: 400 ms after it was sent.
    c.plan_frames(&[place(wid(1), rect(100, 0, 100, 100))]);
    c.reconcile(&[seen(wid(1), rect(0, 0, 100, 100))], &none(), t0);
    c.reconcile(
        &[seen(wid(1), rect(100, 0, 100, 100))],
        &none(),
        at(t0, 400),
    );

    // Window 2 now asks for the space window 1 still holds, while window 1
    // is asked to leave it.
    c.plan_frames(&[
        place(wid(1), rect(300, 0, 100, 100)),
        place(wid(2), rect(100, 0, 100, 100)),
    ]);
    let now = at(t0, 1000);
    let r = c.reconcile(
        &[
            seen(wid(1), rect(100, 0, 100, 100)),
            seen(wid(2), rect(500, 0, 100, 100)),
        ],
        &none(),
        now,
    );

    assert_eq!(r.corrections, vec![request(wid(1), rect(300, 0, 100, 100))]);
    let wake = c.next_deadline().expect("a request is awaited");
    assert!(
        wake <= at(now, 125),
        "the held window wakes the tick after a quarter of the settle time"
    );
}

fn view(conciliator: &LayoutConciliator, now: Instant) -> OrderView {
    conciliator.orders_view(now)[0]
}

/// While a request is out, the window stands where it was asked or on the ordered frame, there
/// also in another size. A frame clear of both comes from outside Tessera.
#[test]
fn a_frame_clear_of_the_old_and_the_ordered_place_is_not_the_work_of_the_order() {
    let t0 = Instant::now();
    let (old, wanted) = (rect(0, 0, 400, 600), rect(500, 0, 400, 600));
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), wanted)]);
    c.reconcile(&[seen(wid(1), old)], &none(), t0);

    let order = view(&c, t0);
    assert!(order.may_show(old));
    assert!(order.may_show(rect(500, 0, 900, 600)), "a clamp overhangs");
    assert!(!order.may_show(rect(1500, 50, 640, 700)));
}

/// The request of a replaced order can still land after the new one went out. An order the
/// window had already applied leaves no such echo.
#[test]
fn only_an_order_replaced_in_flight_can_land_late() {
    let t0 = Instant::now();
    let old = rect(0, 0, 400, 600);
    let (first, second) = (rect(1500, 0, 400, 600), rect(500, 0, 400, 600));

    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), first)]);
    c.reconcile(&[seen(wid(1), old)], &none(), t0);
    c.plan_frames(&[place(wid(1), second)]);
    c.reconcile(&[seen(wid(1), old)], &none(), at(t0, 10));
    assert!(view(&c, at(t0, 10)).may_show(first));

    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), first)]);
    c.reconcile(&[seen(wid(1), old)], &none(), t0);
    c.reconcile(&[seen(wid(1), first)], &none(), at(t0, 10));
    c.plan_frames(&[place(wid(1), second)]);
    c.reconcile(&[seen(wid(1), old)], &none(), at(t0, 20));
    assert!(!view(&c, at(t0, 20)).may_show(first));
}

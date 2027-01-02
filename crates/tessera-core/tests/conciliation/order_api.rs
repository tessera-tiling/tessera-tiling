// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Instant;

use tessera_core::conciliation::*;
use tessera_core::geometry::Rect;

use super::common::*;
use crate::conciliation::rects::rect;
use crate::conciliation::seams::*;

#[test]
fn a_window_waiting_on_several_requests_is_pending_once() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.order(wid(1), StateOrder::Iconify);
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    let observed = [seen(wid(1), rect(0, 0, 80, 100))];
    assert_eq!(c.reconcile(&observed, &none(), t0).corrections.len(), 3);

    let r = c.reconcile(&observed, &none(), at(t0, 100));

    assert_eq!(r.pending, vec![wid(1)]);
    assert_eq!(r.corrections, vec![]);
}

#[test]
fn a_suppressed_outcome_explains_the_frame_and_stops_requests() {
    let t0 = Instant::now();
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
    c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), t0);
    let suppressed = outcome(
        wid(1),
        rect(0, 0, 100, 100),
        rect(300, 0, 50, 100),
        SettleStatus::Suppressed,
    );
    c.settle(suppressed);

    for millis in [10, 600, 5000] {
        c.plan_frames(&[place(wid(1), rect(0, 0, 100, 100))]);
        let r = c.reconcile(
            &[seen(wid(1), rect(300, 0, 50, 100))],
            &none(),
            at(t0, millis),
        );
        assert_silent(&r);
        assert_eq!(r.explained, vec![suppressed], "at {millis} ms");
        assert!(r.converged());
    }
}

#[test]
fn a_new_request_discards_the_answer_to_the_previous_one() {
    let t0 = Instant::now();
    let order = rect(0, 0, 100, 100);
    let clamped_to = rect(0, 0, 80, 100);
    let clamped = outcome(wid(1), order, clamped_to, SettleStatus::Clamped);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), order)]);
    c.reconcile(&[seen(wid(1), rect(300, 0, 50, 100))], &none(), t0);
    c.settle(clamped);
    let r = c.reconcile(&[seen(wid(1), clamped_to)], &none(), at(t0, 10));
    assert_eq!(r.explained, vec![clamped]);

    // The user drags the window away and a new request goes out.
    let r = c.reconcile(&[seen(wid(1), rect(500, 0, 50, 100))], &none(), at(t0, 600));
    assert_eq!(r.corrections, vec![request(wid(1), order)]);

    // The window sits at the clamped frame again, but this request has not
    // been answered: the old answer must not explain it.
    let r = c.reconcile(&[seen(wid(1), clamped_to)], &none(), at(t0, 610));
    assert_eq!(r.explained, vec![]);
    assert_eq!(r.pending, vec![wid(1)]);

    c.settle(clamped);
    let r = c.reconcile(&[seen(wid(1), clamped_to)], &none(), at(t0, 620));
    assert_eq!(r.explained, vec![clamped]);
}

#[test]
fn a_new_workspace_target_starts_a_fresh_budget() {
    let t0 = Instant::now();
    let move_to = |workspace| Correction::MoveToWorkspace {
        window: wid(1),
        workspace,
        movement: None,
    };
    let observed = [on(wid(1), ws(0))];
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    c.reconcile(&observed, &none(), t0);
    let r = c.reconcile(&observed, &none(), at(t0, 500));
    assert_eq!(r.divergences, vec![wrong_workspace(2, 0, 2)]);

    // Repeating the target keeps the budget; another target does not.
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    let r = c.reconcile(&observed, &none(), at(t0, 1000));
    assert_eq!(r.corrections, vec![]);
    c.order(wid(1), StateOrder::Workspace(ws(3)));
    let r = c.reconcile(&observed, &none(), at(t0, 1010));
    assert_eq!(r.corrections, vec![move_to(ws(3))]);
    assert_eq!(r.divergences, vec![wrong_workspace(3, 0, 1)]);
}

#[test]
fn an_outcome_explains_a_frame_only_when_every_edge_matches() {
    let t0 = Instant::now();
    let order = Rect::new(0, 0, 100, 100).unwrap();
    let clamped_to = Rect::new(0, 0, 80, 100).unwrap();
    let off = Rect::new(300, 50, 50, 50).unwrap();
    let clamped = outcome(wid(1), order, clamped_to, SettleStatus::Clamped);
    let cases = [
        ("width", Rect::new(0, 0, 90, 100).unwrap()),
        ("y", Rect::new(0, 5, 80, 100).unwrap()),
        ("height", Rect::new(0, 0, 80, 120).unwrap()),
    ];

    for (edge, observed) in cases {
        let mut c = conciliator();
        c.plan_frames(&[place(wid(1), order)]);
        c.reconcile(&[seen(wid(1), off)], &none(), t0);
        c.settle(clamped);

        // Same `x` as the effective frame, another `{edge}`: a window the
        // answer does not account for.
        let r = c.reconcile(&[seen(wid(1), observed)], &none(), at(t0, 10));
        assert_eq!(r.explained, vec![], "{edge}");
        assert_eq!(r.corrections, vec![request(wid(1), order)], "{edge}");
        assert_eq!(
            r.divergences,
            vec![mismatch(wid(1), order, observed, 2)],
            "{edge}"
        );
    }
}

#[test]
fn a_late_outcome_of_an_earlier_identical_frame_is_taken_for_the_current_order() {
    let t0 = Instant::now();
    let a = rect(0, 0, 100, 100);
    let b = rect(0, 0, 200, 100);
    let clamped_to = rect(0, 0, 80, 100);
    let observed = [seen(wid(1), clamped_to)];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), a)]);
    assert_eq!(
        c.reconcile(&observed, &none(), t0).corrections,
        vec![request(wid(1), a)]
    );
    c.plan_frames(&[place(wid(1), b)]);
    assert_eq!(
        c.reconcile(&observed, &none(), at(t0, 10)).corrections,
        vec![request(wid(1), b)]
    );
    c.plan_frames(&[place(wid(1), a)]);
    assert_eq!(
        c.reconcile(&observed, &none(), at(t0, 20)).corrections,
        vec![request(wid(1), a)]
    );

    // The answer to the first A arrives only now. The conciliator ties an answer to its
    // order by the requested frame, so it is the answer to the current A:
    // the window manager clamped that frame, and it would clamp it again.
    let late = outcome(wid(1), a, clamped_to, SettleStatus::Clamped);
    c.settle(late);
    let r = c.reconcile(&observed, &none(), at(t0, 30));

    assert_eq!(r.explained, vec![late]);
    assert_eq!(r.corrections, vec![]);
    assert!(r.converged());
}

#[test]
fn a_withdrawn_order_is_neither_kept_nor_corrected() {
    let start = Instant::now();
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Iconify);
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    c.reconcile(&[on(wid(1), ws(0))], &none(), start);

    // Withdrawing another order than the current one changes nothing.
    c.withdraw(wid(1), Order::Workspace(ws(1)));
    assert!(c.generation(wid(1), &Order::Workspace(ws(2))).is_some());

    c.withdraw(wid(1), Order::Iconify);
    assert_eq!(c.generation(wid(1), &Order::Iconify), None);
    assert!(c.generation(wid(1), &Order::Workspace(ws(2))).is_some());
    let later = c.reconcile(&[on(wid(1), ws(0))], &none(), at(start, 500));
    assert_eq!(
        later.corrections,
        vec![Correction::MoveToWorkspace {
            window: wid(1),
            workspace: ws(2),
            movement: None,
        }]
    );
    assert!(
        later
            .divergences
            .iter()
            .all(|divergence| divergence.kind != DivergenceKind::StillMapped),
        "{later:?}"
    );
}

#[test]
fn a_one_off_frame_order_survives_plan_frames_until_confirmed() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let moved = rect(500, 0, 100, 100);
    c.order_frame(wid(1), moved);
    c.plan_frames(&[place(wid(2), rect(0, 0, 100, 100))]);

    let r = c.reconcile(&[seen(wid(1), rect(0, 0, 100, 100))], &none(), t0);
    assert_eq!(r.corrections, vec![request(wid(1), moved)]);

    c.plan_frames(&[place(wid(2), rect(0, 0, 100, 100))]);
    let r = c.reconcile(&[seen(wid(1), moved)], &none(), at(t0, 50));
    assert_eq!(r.corrections, vec![]);

    // Confirmed: the order ended, so a later move by the user is adopted.
    let r = c.reconcile(&[seen(wid(1), rect(0, 0, 100, 100))], &none(), at(t0, 100));
    assert_eq!(r.corrections, vec![]);
}

#[test]
fn a_one_off_frame_order_for_a_window_nothing_shows_ends() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let moved = rect(500, 0, 100, 100);
    c.order_frame(wid(1), moved);

    c.reconcile(&[], &none(), t0);

    assert_eq!(c.generation(wid(1), &Order::Frame(moved)), None);
}

#[test]
fn a_one_off_order_survives_one_observation_without_its_window() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let moved = rect(500, 0, 100, 100);
    c.order_frame(wid(1), moved);
    let r = c.reconcile(&[seen(wid(1), rect(0, 0, 100, 100))], &none(), t0);
    assert_eq!(r.corrections, vec![request(wid(1), moved)]);

    c.reconcile(&[], &none(), at(t0, 50));

    assert!(c.generation(wid(1), &Order::Frame(moved)).is_some());
}

#[test]
fn a_one_off_order_ends_when_the_window_stays_absent_past_the_deadline() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let moved = rect(500, 0, 100, 100);
    c.order_frame(wid(1), moved);
    c.reconcile(&[seen(wid(1), rect(0, 0, 100, 100))], &none(), t0);

    c.reconcile(&[], &none(), at(t0, 50));
    c.reconcile(&[], &none(), at(t0, 60_000));

    assert_eq!(c.generation(wid(1), &Order::Frame(moved)), None);
}

#[test]
fn a_one_off_frame_order_a_window_never_confirms_ends_with_its_budget() {
    let t0 = Instant::now();
    let mut c = conciliator();
    let moved = rect(500, 0, 100, 100);
    let stuck = [seen(wid(1), rect(0, 0, 100, 100))];
    c.order_frame(wid(1), moved);

    let mut last = None;
    for step in 0..40 {
        last = c
            .reconcile(&stuck, &none(), at(t0, step * 700))
            .divergences
            .last()
            .copied();
        if c.generation(wid(1), &Order::Frame(moved)).is_none() {
            break;
        }
    }

    assert_eq!(c.generation(wid(1), &Order::Frame(moved)), None);
    assert!(last.is_some_and(|divergence| divergence.exhausted));
}

#[test]
fn orders_view_reports_running_wait_and_attempts() {
    use std::time::Duration;

    let t0 = Instant::now();
    let tile = rect(0, 0, 100, 100);
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), tile)]);
    c.order(wid(2), StateOrder::Iconify);
    assert_eq!(
        c.orders_view(t0)
            .iter()
            .map(|view| (view.window, view.attempts, view.wait))
            .collect::<Vec<_>>(),
        vec![
            (wid(1), 0, OrderWait::Unsent),
            (wid(2), 0, OrderWait::Unsent)
        ]
    );

    c.reconcile(&[seen(wid(1), rect(50, 0, 100, 100))], &none(), t0);
    let view = c.orders_view(at(t0, 100));
    assert_eq!(view[0].order, Order::Frame(tile));
    assert_eq!(view[0].attempts, 1);
    assert_eq!(
        view[0].wait,
        OrderWait::Running {
            due_in: Duration::from_millis(400)
        }
    );
    assert!(!view[0].given_up && !view[0].slow);
}

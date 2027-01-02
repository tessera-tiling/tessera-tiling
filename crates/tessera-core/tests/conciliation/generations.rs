// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Instant;

use tessera_core::conciliation::*;
use tessera_core::model::WorkspaceId;

use super::common::*;
use crate::conciliation::rects::rect;

#[test]
fn an_explicit_repeat_of_a_given_up_order_starts_a_fresh_budget() {
    let start = Instant::now();
    let mut c = conciliator();
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    let mut last = None;
    for millis in [0, 500, 1000] {
        last = Some(c.reconcile(&[on(wid(1), ws(0))], &none(), at(start, millis)));
    }
    assert!(last.unwrap().divergences[0].exhausted, "given up");

    // Repeating it through `order` keeps the spent budget: a caller that
    // re-derives the same order on every pass cannot loop.
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    let kept = c.reconcile(&[on(wid(1), ws(0))], &none(), at(start, 1500));
    assert_eq!(kept.corrections, vec![]);

    // An explicit repeat (the user asked again) starts over.
    c.reissue(wid(1), StateOrder::Workspace(ws(2)));
    let fresh = c.reconcile(&[on(wid(1), ws(0))], &none(), at(start, 2000));
    assert_eq!(
        fresh.corrections,
        vec![Correction::MoveToWorkspace {
            window: wid(1),
            workspace: ws(2),
            movement: None,
        }]
    );
    assert_eq!(
        fresh.divergences,
        vec![Divergence {
            window: wid(1),
            kind: DivergenceKind::WrongWorkspace {
                expected: ws(2),
                observed: ws(0),
            },
            attempts: 1,
            exhausted: false,
        }]
    );
}

#[test]
fn a_plan_repeating_an_exhausted_frame_keeps_its_spent_budget() {
    let start = Instant::now();
    let mut c = conciliator();
    let tile = rect(0, 0, 100, 100);
    let away = seen(wid(1), rect(50, 0, 100, 100));
    for millis in [0, 500, 1000] {
        c.plan_frames(&[place(wid(1), tile)]);
        c.reconcile(&[away], &none(), at(start, millis));
    }
    c.plan_frames(&[place(wid(1), tile)]);
    let later = c.reconcile(&[away], &none(), at(start, 1500));
    assert_eq!(later.corrections, vec![]);
    assert_eq!(
        later.divergences,
        vec![exhausted(mismatch(wid(1), tile, rect(50, 0, 100, 100), 2))]
    );
}

#[test]
fn a_generation_names_only_the_current_order_of_its_kind() {
    let mut c = conciliator();
    let (a, b) = (rect(0, 0, 100, 100), rect(100, 0, 100, 100));
    c.plan_frames(&[place(wid(1), a)]);
    c.order(wid(1), StateOrder::Workspace(ws(2)));
    assert!(c.generation(wid(1), &Order::Frame(a)).is_some());
    assert!(c.generation(wid(1), &Order::Frame(b)).is_none());
    assert!(c.generation(wid(1), &Order::Workspace(ws(2))).is_some());
    assert!(c.generation(wid(1), &Order::Iconify).is_none());

    // A dropped order has none, and a satisfied iconify is dropped.
    c.plan_frames(&[]);
    assert!(c.generation(wid(1), &Order::Frame(a)).is_none());
    c.order(wid(2), StateOrder::Iconify);
    assert!(c.generation(wid(2), &Order::Iconify).is_some());
    let _ = c.reconcile(&[iconified(wid(2))], &none(), Instant::now());
    assert!(c.generation(wid(2), &Order::Iconify).is_none());
}

#[test]
fn the_generation_changes_on_a_stable_refill_and_not_otherwise() {
    let t0 = Instant::now();
    let order = rect(0, 0, 100, 100);
    let frame = Order::Frame(order);
    let wrong = [seen(wid(1), rect(0, 0, 80, 100))];
    let right = [seen(wid(1), order)];
    let mut c = conciliator();
    assert_eq!(c.generation(wid(1), &frame), None, "no order yet");
    c.plan_frames(&[place(wid(1), order)]);
    let first = c.generation(wid(1), &frame).expect("the order is held");
    assert_eq!(c.generation(wid(1), &Order::Iconify), None);
    assert_eq!(c.generation(wid(2), &frame), None);
    assert_eq!(
        c.generation(wid(1), &Order::Frame(rect(5, 0, 100, 100))),
        None
    );

    // Spending the budget, giving up and planning the same frame again keep
    // the generation: it is still the same budget.
    c.reconcile(&wrong, &none(), t0);
    c.reconcile(&wrong, &none(), at(t0, 500));
    let given_up = c.reconcile(&wrong, &none(), at(t0, 1000));
    assert!(given_up.divergences[0].exhausted);
    c.plan_frames(&[place(wid(1), order)]);
    assert_eq!(c.generation(wid(1), &frame), Some(first));

    // In place for exactly the settle timeout, then displaced: the budget
    // refills, and that is a new generation.
    assert_silent(&c.reconcile(&right, &none(), at(t0, 1100)));
    assert_eq!(c.generation(wid(1), &frame), Some(first));
    let refilled = c.reconcile(&wrong, &none(), at(t0, 1600));
    assert_eq!(refilled.corrections, vec![request(wid(1), order)]);
    let second = c.generation(wid(1), &frame).expect("still held");
    assert_ne!(second, first);

    // A displacement before the settle timeout spends the budget in use.
    assert_silent(&c.reconcile(&right, &none(), at(t0, 1700)));
    c.reconcile(&wrong, &none(), at(t0, 1800));
    assert_eq!(c.generation(wid(1), &frame), Some(second));

    // A stable stretch followed by a displacement when nothing was spent
    // gives nothing back: the generation stays.
    let mut fresh = conciliator();
    fresh.plan_frames(&[place(wid(1), order)]);
    let start = fresh.generation(wid(1), &frame);
    assert_silent(&fresh.reconcile(&right, &none(), t0));
    fresh.reconcile(&wrong, &none(), at(t0, 600));
    assert_eq!(fresh.generation(wid(1), &frame), start);
}

#[test]
fn a_reissued_order_has_a_new_generation_even_with_the_same_value() {
    let give = StateOrder::Workspace(WorkspaceId::new(2));
    let throw = Order::from(give);
    let mut c = conciliator();
    assert_eq!(c.generation(wid(1), &throw), None, "no order yet");
    c.order(wid(1), give);
    let first = c.generation(wid(1), &throw).expect("the order is held");

    // Giving the same order again keeps it: the same issue.
    c.order(wid(1), give);
    assert_eq!(c.generation(wid(1), &throw), Some(first));

    // An explicit reissue, with the very same value, is a new issue.
    c.reissue(wid(1), give);
    let second = c.generation(wid(1), &throw).expect("still held");
    assert_ne!(second, first);
    c.reissue(wid(1), give);
    let third = c.generation(wid(1), &throw).expect("still held");
    assert_ne!(third, second);
    assert_ne!(third, first, "an issue number is never reused");

    // Another window's order has its own number, never one already used.
    c.order(wid(2), give);
    let other = c.generation(wid(2), &throw).expect("held");
    assert!(![first, second, third].contains(&other));

    // A dropped order issued again is a new issue too.
    c.withdraw(wid(1), throw);
    c.order(wid(1), give);
    let fourth = c.generation(wid(1), &throw).expect("held");
    assert!(![first, second, third, other].contains(&fourth));

    // A plan repeating the same frame is the same issue.
    let frame = rect(0, 0, 100, 100);
    let planned = Order::Frame(frame);
    c.plan_frames(&[place(wid(1), frame)]);
    let before = c.generation(wid(1), &planned).expect("held");
    c.plan_frames(&[place(wid(1), frame)]);
    assert_eq!(c.generation(wid(1), &planned), Some(before));
}

#[test]
fn give_up_is_emitted_once_per_generation_and_again_after_refill() {
    let t0 = Instant::now();
    let tile = rect(0, 0, 100, 100);
    let frame = Order::Frame(tile);
    let away = [seen(wid(1), rect(50, 0, 100, 100))];
    let right = [seen(wid(1), tile)];
    let mut c = conciliator();
    c.plan_frames(&[place(wid(1), tile)]);
    let first = c.generation(wid(1), &frame).expect("the order is held");

    assert!(c.reconcile(&away, &none(), t0).give_up.is_empty());
    assert!(c.reconcile(&away, &none(), at(t0, 500)).give_up.is_empty());
    let spent = c.reconcile(&away, &none(), at(t0, 1000));
    assert_eq!(
        spent.give_up,
        vec![GiveUp {
            window: wid(1),
            order: frame,
            generation: first,
            action: GiveUpAction::Announce,
            divergence: exhausted(mismatch(wid(1), tile, rect(50, 0, 100, 100), 2)),
            movement: None,
        }]
    );

    // Still exhausted on every later tick, announced no more.
    let later = c.reconcile(&away, &none(), at(t0, 1500));
    assert_eq!(later.divergences.len(), 1);
    assert!(later.give_up.is_empty());

    // Steady for the settle timeout, displaced again: a refilled budget is a
    // new generation, and its give-up is emitted again.
    assert_silent(&c.reconcile(&right, &none(), at(t0, 1600)));
    c.reconcile(&away, &none(), at(t0, 2200));
    c.reconcile(&away, &none(), at(t0, 2700));
    let again = c.reconcile(&away, &none(), at(t0, 3200));
    let second = c.generation(wid(1), &frame).expect("still held");
    assert_ne!(second, first);
    assert_eq!(again.give_up.len(), 1);
    assert_eq!(again.give_up[0].generation, second);
}

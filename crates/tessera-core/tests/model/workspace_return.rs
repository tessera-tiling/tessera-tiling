// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};

use tessera_core::model::WorkspaceId;
use tessera_core::workspace::{
    PendingReturn, RETURN_ATTEMPTS, ReturnEffect, ReturnInput, ReturnOutcome, step,
};

const HOME: WorkspaceId = WorkspaceId::new(1);
const AWAY: WorkspaceId = WorkspaceId::new(2);
const ELSEWHERE: WorkspaceId = WorkspaceId::new(3);

fn pending(now: Instant) -> PendingReturn {
    PendingReturn::new(HOME, AWAY, now + Duration::from_secs(1))
}

fn input(now: Instant, active: WorkspaceId, outcome: Option<ReturnOutcome>) -> ReturnInput {
    ReturnInput {
        now,
        active,
        outcome,
    }
}

#[test]
fn a_return_waits_for_its_deadline() {
    let start = Instant::now();
    let (left, effect) = step(pending(start), input(start, AWAY, None));
    assert_eq!(left, Some(pending(start)));
    assert_eq!(effect, None);
}

#[test]
fn a_due_return_asks_for_the_activation_and_stays() {
    let start = Instant::now();
    let due = start + Duration::from_secs(1);
    let (left, effect) = step(pending(start), input(due, AWAY, None));
    assert_eq!(left, Some(pending(start)));
    assert_eq!(effect, Some(ReturnEffect::Activate(HOME)));
}

#[test]
fn the_newest_throw_decides_where_the_user_ends_up() {
    let start = Instant::now();
    let due = start + Duration::from_secs(1);
    let newer = PendingReturn::new(ELSEWHERE, AWAY, start + Duration::from_secs(1));
    let (_, effect) = step(newer, input(due, AWAY, None));
    assert_eq!(effect, Some(ReturnEffect::Activate(ELSEWHERE)));
}

#[test]
fn leaving_the_destination_cancels_the_return() {
    let start = Instant::now();
    let due = start + Duration::from_secs(1);
    let (left, effect) = step(pending(start), input(due, ELSEWHERE, None));
    assert_eq!(left, None);
    assert_eq!(effect, None);
}

#[test]
fn a_refusal_is_reported_and_dropped() {
    let start = Instant::now();
    let due = start + Duration::from_secs(1);
    let (left, effect) = step(
        pending(start),
        input(due, AWAY, Some(ReturnOutcome::Refused)),
    );
    assert_eq!(left, None);
    assert_eq!(effect, Some(ReturnEffect::Report));
}

#[test]
fn success_clears_the_return() {
    let start = Instant::now();
    let due = start + Duration::from_secs(1);
    let (left, effect) = step(
        pending(start),
        input(due, AWAY, Some(ReturnOutcome::Activated)),
    );
    assert_eq!(left, None);
    assert_eq!(effect, None);
}

#[test]
fn a_failing_return_is_dropped_after_the_attempt_limit() {
    let start = Instant::now();
    let due = start + Duration::from_secs(1);
    let mut current = Some(pending(start));
    for attempt in 1..=RETURN_ATTEMPTS {
        let (left, effect) = step(
            current.expect("still pending"),
            input(due, AWAY, Some(ReturnOutcome::Failed)),
        );
        assert_eq!(effect, Some(ReturnEffect::Fail));
        assert_eq!(left.is_some(), attempt < RETURN_ATTEMPTS);
        current = left;
    }
    assert_eq!(current, None);
}

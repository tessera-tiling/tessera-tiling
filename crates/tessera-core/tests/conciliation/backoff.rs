// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};

use tessera_core::backoff::{Backoff, BackoffPolicy, FailureStreak};

const MS: fn(u64) -> Duration = Duration::from_millis;

#[test]
fn first_two_failures_do_not_open_the_circuit() {
    let mut backoff = Backoff::default();
    let now = Instant::now();
    for _ in 0..2 {
        backoff.record_failure(now);
        assert!(backoff.admit(now));
    }
}

#[test]
fn third_failure_opens_for_100ms_then_doubles() {
    let mut backoff = Backoff::default();
    let now = Instant::now();
    for _ in 0..3 {
        backoff.record_failure(now);
    }
    assert!(!backoff.admit(now + MS(99)));
    assert!(backoff.admit(now + MS(100)));
    backoff.record_failure(now);
    assert_eq!(backoff.next_at(), Some(now + MS(200)));
}

#[test]
fn cooldown_is_capped_at_five_seconds() {
    let mut backoff = Backoff::default();
    let now = Instant::now();
    for _ in 0..100 {
        backoff.record_failure(now);
    }
    assert_eq!(backoff.next_at(), Some(now + Duration::from_secs(5)));
}

#[test]
fn success_resets_the_circuit_and_the_failure_count() {
    let mut backoff = Backoff::default();
    let now = Instant::now();
    for _ in 0..5 {
        backoff.record_failure(now);
    }
    backoff.record_success();
    assert!(backoff.admit(now));
    backoff.record_failure(now);
    assert!(backoff.admit(now));
}

#[test]
fn streak_is_terminal_on_the_threshold_failure() {
    let mut streak = FailureStreak::new(10);
    for _ in 1..10 {
        assert!(!streak.record_failure());
    }
    assert!(streak.record_failure());
    assert_eq!(streak.count(), 10);
}

#[test]
fn streak_reset_starts_the_count_over() {
    let mut streak = FailureStreak::new(10);
    for _ in 0..9 {
        assert!(!streak.record_failure());
    }
    streak.reset();
    assert_eq!(streak.count(), 0);
    for _ in 0..9 {
        assert!(!streak.record_failure());
    }
    assert!(streak.record_failure());
}

#[test]
fn policy_threshold_one_doubles_from_five_to_sixty_seconds() {
    let mut backoff = Backoff::with_policy(BackoffPolicy {
        threshold: 1,
        base: Duration::from_secs(5),
        max: Duration::from_secs(60),
    });
    let now = Instant::now();
    let seen: Vec<Duration> = (0..6)
        .map(|_| {
            backoff.record_failure(now);
            backoff.next_at().unwrap() - now
        })
        .collect();
    let secs: Vec<u64> = seen.iter().map(Duration::as_secs).collect();
    assert_eq!(secs, [5, 10, 20, 40, 60, 60]);
}

#[test]
fn success_keeps_the_policy() {
    let mut backoff = Backoff::with_policy(BackoffPolicy {
        threshold: 1,
        base: Duration::from_secs(5),
        max: Duration::from_secs(60),
    });
    let now = Instant::now();
    backoff.record_failure(now);
    backoff.record_success();
    backoff.record_failure(now);
    assert_eq!(backoff.next_at(), Some(now + Duration::from_secs(5)));
}

#[test]
fn cooldown_is_capped_for_any_policy() {
    let policy = BackoffPolicy {
        threshold: 1,
        base: MS(1),
        max: MS(10_000),
    };
    let mut backoff = Backoff::with_policy(policy);
    let now = Instant::now();
    for _ in 0..100 {
        backoff.record_failure(now);
    }
    assert_eq!(backoff.next_at(), Some(now + policy.max));
}

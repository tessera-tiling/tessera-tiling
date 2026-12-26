// SPDX-License-Identifier: GPL-3.0-or-later
//! Exponential backoff circuit: the pure rule behind "stop retrying a failing
//! helper for a while". Time enters as a parameter; the core never reads a clock.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Consecutive failures tolerated before the circuit opens.
pub const FREE_FAILURES: u32 = 3;
/// Consecutive backend reconciliation failures that end the controller.
pub const BACKEND_FAILURE_LIMIT: u32 = 10;
/// First cooldown once the circuit opens.
pub const BASE_COOLDOWN: Duration = Duration::from_millis(100);
/// Cooldown ceiling.
pub const MAX_COOLDOWN: Duration = Duration::from_secs(5);

/// When a [`Backoff`] opens and how its cooldown grows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackoffPolicy {
    /// Consecutive failures at which the circuit opens (the first cooldown).
    pub threshold: u32,
    /// First cooldown; it doubles per further failure.
    pub base: Duration,
    /// Cooldown ceiling.
    pub max: Duration,
}

impl Default for BackoffPolicy {
    fn default() -> Self {
        Self {
            threshold: FREE_FAILURES,
            base: BASE_COOLDOWN,
            max: MAX_COOLDOWN,
        }
    }
}

impl BackoffPolicy {
    /// Opens on first failure and retries at one constant delay.
    #[must_use]
    pub const fn fixed(delay: Duration) -> Self {
        Self {
            threshold: 1,
            base: delay,
            max: delay,
        }
    }
}

/// Circuit breaker state. After `threshold` consecutive failures it admits at
/// most one probe per cooldown, doubling from `base` to `max`. The default
/// policy is [`FREE_FAILURES`], [`BASE_COOLDOWN`], [`MAX_COOLDOWN`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Backoff {
    policy: BackoffPolicy,
    failures: u32,
    not_before: Option<Instant>,
}

impl Backoff {
    #[must_use]
    pub fn with_policy(policy: BackoffPolicy) -> Self {
        Self {
            policy,
            failures: 0,
            not_before: None,
        }
    }

    /// Whether a call may go ahead at `now`.
    #[must_use]
    pub fn admit(&self, now: Instant) -> bool {
        self.not_before.is_none_or(|not_before| now >= not_before)
    }

    /// Earliest instant the next call is admitted, if the circuit is open.
    #[must_use]
    pub fn next_at(&self) -> Option<Instant> {
        self.not_before
    }

    pub fn record_failure(&mut self, now: Instant) {
        self.failures = self.failures.saturating_add(1);
        let BackoffPolicy {
            threshold,
            base,
            max,
        } = self.policy;
        if self.failures >= threshold {
            // Past 31 doublings `1 << exponent` overflows; the cap is long reached.
            let exponent = (self.failures - threshold).min(31);
            let cooldown = base.checked_mul(1 << exponent).map_or(max, |d| d.min(max));
            self.not_before = Some(now + cooldown);
        }
    }

    pub fn record_success(&mut self) {
        *self = Self::with_policy(self.policy);
    }
}

/// Counts consecutive failures against a terminal threshold. No time involved.
#[derive(Clone, Copy, Debug)]
pub struct FailureStreak {
    threshold: u32,
    count: u32,
}

impl FailureStreak {
    #[must_use]
    pub fn new(threshold: u32) -> Self {
        Self {
            threshold,
            count: 0,
        }
    }

    /// Counts one failure; true once the streak reaches the threshold.
    pub fn record_failure(&mut self) -> bool {
        self.count = self.count.saturating_add(1);
        self.count >= self.threshold
    }

    pub fn reset(&mut self) {
        self.count = 0;
    }

    #[must_use]
    pub fn count(&self) -> u32 {
        self.count
    }
}

/// How long a failure stays away before it counts as a new one.
pub const FAILURE_QUIET: Duration = Duration::from_secs(10);

/// Tells a failure that keeps coming, such as a view that fails at each drawing, only once.
#[derive(Clone, Debug, Default)]
pub struct RepeatedFailures(HashMap<String, Instant>);

impl RepeatedFailures {
    /// Whether `failure` at `now` is news: it did not come in the last [`FAILURE_QUIET`].
    pub fn is_news(&mut self, failure: &str, now: Instant) -> bool {
        self.0
            .retain(|_, last| now.saturating_duration_since(*last) < FAILURE_QUIET);
        self.0.insert(failure.to_owned(), now).is_none()
    }
}

/// Maximum distinct observation failures retained before warnings may repeat.
pub const MAX_WARNED_FAILURES: usize = 256;

#[cfg(test)]
mod tests {
    use super::{Backoff, BackoffPolicy, FAILURE_QUIET, RepeatedFailures};
    use std::time::{Duration, Instant};

    #[test]
    fn a_failure_that_keeps_coming_is_news_once_and_again_after_a_quiet_time() {
        let start = Instant::now();
        let mut failures = RepeatedFailures::default();
        let second = Duration::from_secs(1);

        assert!(failures.is_news("view", start));
        for at in 1..=30 {
            assert!(!failures.is_news("view", start + second * at));
        }
        assert!(failures.is_news("another view", start + second * 30));
        assert!(failures.is_news("view", start + second * 30 + FAILURE_QUIET));
    }

    #[test]
    fn fixed_policy_retries_after_first_failure_at_same_delay() {
        let now = Instant::now();
        let delay = Duration::from_secs(7);
        let mut backoff = Backoff::with_policy(BackoffPolicy::fixed(delay));

        backoff.record_failure(now);
        assert_eq!(backoff.next_at(), Some(now + delay));
        backoff.record_failure(now + delay);
        assert_eq!(backoff.next_at(), Some(now + delay * 2));
    }
}

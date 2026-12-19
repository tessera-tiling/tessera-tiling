// SPDX-License-Identifier: GPL-3.0-or-later
//! When a pick by click gives up.

use std::time::Instant;

use crate::timing::PICK_TIMEOUT;

/// The instant a running pick ends without a click, fixed when the pick starts.
///
/// Pattern: none; one value and one comparison. Backends that start a pick share the rule and
/// the clock they read stays their own, so tests drive it with a fake clock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PickDeadline(Instant);

impl PickDeadline {
    /// The deadline of a pick that starts at `now`.
    #[must_use]
    pub fn starting_at(now: Instant) -> Self {
        Self(now + PICK_TIMEOUT)
    }

    /// Whether the pick must end at `now`; the deadline instant itself is already late.
    #[must_use]
    pub fn has_passed(self, now: Instant) -> bool {
        now >= self.0
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn expires_exactly_at_the_pick_timeout() {
        let start = Instant::now();
        let deadline = PickDeadline::starting_at(start);
        let just_before = start + PICK_TIMEOUT - Duration::from_millis(1);
        assert!(!deadline.has_passed(just_before));
        assert!(deadline.has_passed(start + PICK_TIMEOUT));
    }
}

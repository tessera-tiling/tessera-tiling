// SPDX-License-Identifier: GPL-3.0-or-later
//! A settable wall clock for profile tests.

use std::sync::Mutex;

use tessera_core::profiles::{Fact, LocalTime, UnknownReason, WallClock};

/// Reports the local time a test sets; starts `Unknown(NotYetObserved)`.
pub struct FakeWallClock(Mutex<Fact<LocalTime>>);

impl Default for FakeWallClock {
    fn default() -> Self {
        Self(Mutex::new(Fact::Unknown(UnknownReason::NotYetObserved)))
    }
}

impl FakeWallClock {
    /// Moves the clock, as time passing or a time zone change would.
    pub fn set(&self, now: Fact<LocalTime>) {
        *self.0.lock().unwrap() = now;
    }
}

impl WallClock for FakeWallClock {
    fn now_local(&self) -> Fact<LocalTime> {
        *self.0.lock().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use tessera_core::profiles::{LocalMinute, TimeCondition, Weekday};

    use super::*;

    #[test]
    fn a_time_zone_change_moves_the_next_boundary() {
        let evening = TimeCondition {
            days: [Weekday::Mon].into_iter().collect(),
            from: LocalMinute::from_hm(18, 0).unwrap(),
            to: LocalMinute::from_hm(23, 0).unwrap(),
        };
        let clock = FakeWallClock::default();
        let next = |clock: &FakeWallClock| match clock.now_local() {
            Fact::Known(now) => evening.next_change_after(now),
            Fact::Unknown(_) => None,
        };
        assert_eq!(next(&clock), None);
        let at = |hour| LocalTime {
            day: Weekday::Mon,
            minute: LocalMinute::from_hm(hour, 0).unwrap(),
        };
        clock.set(Fact::Known(at(15)));
        assert_eq!(next(&clock), Some(180));
        clock.set(Fact::Known(at(17)));
        assert_eq!(next(&clock), Some(60));
    }
}

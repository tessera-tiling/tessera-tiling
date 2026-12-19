// SPDX-License-Identifier: GPL-3.0-or-later
//! The local wall clock port and the boundaries of `time` conditions.

use super::{Condition, Fact, LocalMinute, LocalTime, TimeCondition, Weekday};

const MINUTES_PER_DAY: u32 = 24 * 60;
const MINUTES_PER_WEEK: u32 = 7 * MINUTES_PER_DAY;

/// The local weekday and wall time in the current time zone; read again on
/// every wake-up, so a time zone change moves the next boundary.
pub trait WallClock {
    fn now_local(&self) -> Fact<LocalTime>;
}

impl LocalTime {
    fn plus_minutes(self, minutes: u32) -> Self {
        let start = self.day as u32 * MINUTES_PER_DAY + u32::from(self.minute.minute_of_day());
        let total = (start + minutes) % MINUTES_PER_WEEK;
        Self {
            day: Weekday::ALL[(total / MINUTES_PER_DAY) as usize],
            minute: LocalMinute((total % MINUTES_PER_DAY) as u16),
        }
    }
}

impl TimeCondition {
    /// Whole minutes from `now` until the condition next changes value;
    /// `None` when it never changes.
    pub fn next_change_after(&self, now: LocalTime) -> Option<u32> {
        let current = self.holds(now);
        (1..=MINUTES_PER_WEEK).find(|&minutes| self.holds(now.plus_minutes(minutes)) != current)
    }
}

/// The earliest change of any `time` condition among `conditions`.
pub fn next_change_after(conditions: &[Condition], now: LocalTime) -> Option<u32> {
    conditions
        .iter()
        .filter_map(|condition| match condition {
            Condition::Time(time) => time.next_change_after(now),
            Condition::Outputs(_) | Condition::FocusedApp(_) | Condition::Network(_) => None,
        })
        .min()
}

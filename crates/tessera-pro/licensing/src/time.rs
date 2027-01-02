// SPDX-License-Identifier: Elastic-2.0
use thiserror::Error;

use crate::lease::MAX_FUTURE_SKEW;

/// What the caller observed, in Unix seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSample {
    /// The system wall clock now.
    pub wall: u64,
    /// The persisted trusted high-water mark (0 when none).
    pub floor: u64,
}

/// The time licence checks use and the high-water mark to persist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectiveTime {
    pub now: u64,
    pub floor: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ClockError {
    /// The wall clock is more than the tolerance behind the trusted floor.
    #[error("error-lease-clock-rollback")]
    Rollback,
}

/// Effective time never moves backwards: a small correction is absorbed by the
/// floor, a larger rollback resolves no time at all until the clock recovers or
/// the caller stores the issue time of a new lease as the floor.
///
/// # Errors
/// [`ClockError::Rollback`] when `wall` is more than five minutes behind the floor.
pub fn effective_time(s: TimeSample) -> Result<EffectiveTime, ClockError> {
    if s.wall.saturating_add(MAX_FUTURE_SKEW) < s.floor {
        return Err(ClockError::Rollback);
    }
    let now = s.wall.max(s.floor);
    Ok(EffectiveTime { now, floor: now })
}

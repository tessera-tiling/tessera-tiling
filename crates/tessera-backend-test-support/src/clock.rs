// SPDX-License-Identifier: GPL-3.0-or-later
//! Controllable monotonic clock for deterministic backend and contract tests.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tessera_backend::operation::{Clock, SystemClock};

/// A monotonic clock moved by hand.
///
/// Tests and harnesses advance it instead of sleeping, so recorded
/// timestamps are exact rather than wall-clock observations.
#[derive(Clone, Debug)]
pub struct FakeClock {
    current: Arc<Mutex<Instant>>,
}

impl FakeClock {
    /// Starts at the current instant; [`Self::advance`] moves it forward.
    #[must_use]
    pub fn new() -> Self {
        Self {
            current: Arc::new(Mutex::new(SystemClock.now())),
        }
    }

    /// Moves the clock forward without sleeping.
    ///
    /// # Panics
    ///
    /// Panics if the fake clock's lock is poisoned.
    pub fn advance(&self, by: Duration) {
        *self.current.lock().expect("fake clock lock") += by;
    }
}

impl Default for FakeClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        *self.current.lock().expect("fake clock lock")
    }

    fn pause(&self, by: Duration) {
        self.advance(by);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_clock_pause_advances_without_sleeping() {
        let clock = FakeClock::new();
        let before = clock.now();
        let started = Instant::now();
        clock.pause(Duration::from_secs(3600));
        assert_eq!(clock.now() - before, Duration::from_secs(3600));
        assert!(started.elapsed() < Duration::from_millis(10));
    }
}

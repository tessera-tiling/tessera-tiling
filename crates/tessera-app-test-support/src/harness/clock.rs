// SPDX-License-Identifier: GPL-3.0-or-later
//! A clock that moves only when the test advances it.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tessera_app::wiring::Clock;

/// A clock that moves only when the test advances it.
///
/// Test clock: it stands in for the
/// session's system clock, so a deadline is reached by [`Self::advance`]
/// instead of by sleeping, and a test that never advances it never reaches
/// one.
#[derive(Clone)]
pub struct ManualClock(Arc<Mutex<Instant>>);

impl ManualClock {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Instant::now())))
    }

    pub fn advance(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

impl Default for ManualClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        *self.0.lock().unwrap()
    }

    /// Waiting moves the clock, so a test sees how long the session waited.
    fn pause(&self, by: Duration) {
        self.advance(by);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The delivery circuit breaker: after repeated stalls or failures the service stops asking the bus for a while.

use std::time::Instant;

use super::{DELIVERY_FAILURE_WINDOW, DELIVERY_STALL_THRESHOLD, NotificationError};

/// Whether the [`DeliveryBreaker`] lets a delivery reach the bus.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Admission {
    /// Try the bus.
    Open,
    /// A recent stall: fail at once without touching the bus.
    Closed,
}

/// Circuit breaker for the session bus, as a pure value: the delivery policy of
/// this bus. A server that owns the bus name but does not answer blocks a
/// delivery for seconds, so a call that fails after blocking at least
/// [`DELIVERY_STALL_THRESHOLD`] closes the bus for [`DELIVERY_FAILURE_WINDOW`] from the end of
/// that call. A failure that came back sooner blocked nothing and leaves the
/// bus open.
#[derive(Clone, Copy, Debug, Default)]
pub struct DeliveryBreaker {
    failed_at: Option<Instant>,
}

impl DeliveryBreaker {
    /// Whether a delivery starting at `now` may reach the bus.
    pub(super) fn admit(&self, now: Instant) -> Admission {
        match self.failed_at {
            Some(failed_at)
                if now.saturating_duration_since(failed_at) < DELIVERY_FAILURE_WINDOW =>
            {
                Admission::Closed
            }
            _ => Admission::Open,
        }
    }

    /// Records an admitted delivery that ran from `started` to `ended`.
    pub(super) fn record(&mut self, started: Instant, ended: Instant, ok: bool) {
        let stalled = ended.saturating_duration_since(started) >= DELIVERY_STALL_THRESHOLD;
        self.failed_at = (!ok && stalled).then_some(ended);
    }

    /// Runs `send` unless the breaker is closed at `clock()`, and records how it went.
    ///
    /// A closed breaker fails at once with [`NotificationError::ServerSilent`] without
    /// calling `send`, so the notifier hands the notice to the HUD. A send that fails
    /// returns its own error.
    // shortcut: still blocks once per window; trigger for async delivery (zbus + glib spawn_local) = a freeze report with a live daemon
    pub fn guard(
        &mut self,
        clock: impl Fn() -> Instant,
        send: impl FnOnce() -> Result<(), NotificationError>,
    ) -> Result<(), NotificationError> {
        let started = clock();
        if self.admit(started) == Admission::Closed {
            return Err(NotificationError::ServerSilent);
        }
        let result = send();
        self.record(started, clock(), result.is_ok());
        result
    }
}

/// Contract of the notification delivery circuit breaker: pure state, injected instants.
#[cfg(test)]
mod tests;

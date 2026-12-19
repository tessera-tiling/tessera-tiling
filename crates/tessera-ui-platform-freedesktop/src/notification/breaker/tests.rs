// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::Cell;
use std::time::{Duration, Instant};

use tessera_ui::notification::NotificationError;

use super::{Admission, DELIVERY_FAILURE_WINDOW, DELIVERY_STALL_THRESHOLD, DeliveryBreaker};

/// A clock a test moves by hand, and a count of how often the guarded send ran.
struct Bus {
    clock: Cell<Instant>,
    calls: Cell<u32>,
}

impl Bus {
    fn new() -> Self {
        Self {
            clock: Cell::new(Instant::now()),
            calls: Cell::new(0),
        }
    }

    fn now(&self) -> Instant {
        self.clock.get()
    }

    fn advance(&self, by: Duration) {
        self.clock.set(self.now() + by);
    }

    /// A send that blocks for `blocked` and fails: a server that owns the name but does
    /// not answer blocks for the whole stall, a daemon that is not up refuses at once.
    fn failing(&self, blocked: Duration) -> impl FnOnce() -> Result<(), NotificationError> + '_ {
        move || {
            self.calls.set(self.calls.get() + 1);
            self.advance(blocked);
            Err(NotificationError::DeliveryFailed("refused".into()))
        }
    }

    fn answering(&self) -> impl FnOnce() -> Result<(), NotificationError> + '_ {
        move || {
            self.calls.set(self.calls.get() + 1);
            Ok(())
        }
    }
}

#[test]
fn a_stall_closes_the_bus_for_the_window_then_reopens_it() {
    let mut breaker = DeliveryBreaker::default();
    let t0 = Instant::now();
    assert_eq!(breaker.admit(t0), Admission::Open);

    let ended = t0 + DELIVERY_STALL_THRESHOLD;
    breaker.record(t0, ended, false);

    assert_eq!(
        breaker.admit(ended + DELIVERY_FAILURE_WINDOW / 2),
        Admission::Closed
    );
    assert_eq!(
        breaker.admit(ended + DELIVERY_FAILURE_WINDOW),
        Admission::Open
    );
}

#[test]
fn the_window_runs_from_the_end_of_the_stalled_call() {
    let mut breaker = DeliveryBreaker::default();
    let t0 = Instant::now();
    let ended = t0 + DELIVERY_STALL_THRESHOLD * 5;
    breaker.record(t0, ended, false);

    let almost = ended + DELIVERY_FAILURE_WINDOW - Duration::from_millis(500);
    assert_eq!(breaker.admit(almost), Admission::Closed);
}

#[test]
fn a_fast_failure_does_not_close_the_bus() {
    let mut breaker = DeliveryBreaker::default();
    let t0 = Instant::now();
    let ended = t0 + Duration::from_millis(1);
    breaker.record(t0, ended, false);

    assert_eq!(breaker.admit(ended), Admission::Open);
}

#[test]
fn a_slow_success_does_not_close_the_bus() {
    let mut breaker = DeliveryBreaker::default();
    let t0 = Instant::now();
    breaker.record(t0, t0 + DELIVERY_STALL_THRESHOLD * 3, true);

    assert_eq!(
        breaker.admit(t0 + DELIVERY_STALL_THRESHOLD * 3),
        Admission::Open
    );
}

#[test]
fn a_delivery_after_the_window_clears_the_closure() {
    let mut breaker = DeliveryBreaker::default();
    let t0 = Instant::now();
    let ended = t0 + DELIVERY_STALL_THRESHOLD;
    breaker.record(t0, ended, false);

    let later = ended + DELIVERY_FAILURE_WINDOW;
    breaker.record(later, later + Duration::from_millis(1), true);

    assert_eq!(
        breaker.admit(later + Duration::from_millis(2)),
        Admission::Open
    );
}

#[test]
fn a_guard_skips_the_send_inside_the_failure_window() {
    let bus = Bus::new();
    let mut breaker = DeliveryBreaker::default();
    assert!(
        breaker
            .guard(|| bus.now(), bus.failing(DELIVERY_STALL_THRESHOLD))
            .is_err()
    );
    let failed_at = bus.now();
    assert_eq!(bus.calls.get(), 1, "the first failure reaches the bus");

    bus.clock.set(failed_at + DELIVERY_FAILURE_WINDOW / 2);
    assert_eq!(
        breaker.guard(|| bus.now(), bus.answering()),
        Err(NotificationError::ServerSilent)
    );
    assert_eq!(
        bus.calls.get(),
        1,
        "inside the window the send is not called"
    );

    bus.clock.set(failed_at + DELIVERY_FAILURE_WINDOW);
    assert_eq!(breaker.guard(|| bus.now(), bus.answering()), Ok(()));
    assert_eq!(
        bus.calls.get(),
        2,
        "after the window the send is called again"
    );
}

#[test]
fn a_new_stall_closes_the_bus_again() {
    let bus = Bus::new();
    let mut breaker = DeliveryBreaker::default();
    let _ = breaker.guard(|| bus.now(), bus.failing(DELIVERY_STALL_THRESHOLD));
    bus.advance(DELIVERY_FAILURE_WINDOW);
    assert_eq!(breaker.guard(|| bus.now(), bus.answering()), Ok(()));

    let _ = breaker.guard(|| bus.now(), bus.failing(DELIVERY_STALL_THRESHOLD));
    bus.advance(DELIVERY_FAILURE_WINDOW / 2);

    assert!(breaker.guard(|| bus.now(), bus.answering()).is_err());
    assert_eq!(bus.calls.get(), 3, "the fourth send never ran");
}

#[test]
fn a_fast_failure_leaves_the_bus_open_and_returns_the_real_error() {
    let bus = Bus::new();
    let mut breaker = DeliveryBreaker::default();
    let refused = Duration::from_millis(1);

    for _ in 0..2 {
        assert_eq!(
            breaker.guard(|| bus.now(), bus.failing(refused)),
            Err(NotificationError::DeliveryFailed("refused".into())),
            "the error is the send's, not the breaker's"
        );
    }
    assert_eq!(bus.calls.get(), 2, "the second call reaches the bus");

    bus.advance(Duration::from_millis(503));
    assert_eq!(breaker.guard(|| bus.now(), bus.answering()), Ok(()));
    assert_eq!(bus.calls.get(), 3, "the daemon is used once it is up");
}

#[test]
fn the_guard_counts_the_window_from_the_end_of_the_stalled_send() {
    let bus = Bus::new();
    let mut breaker = DeliveryBreaker::default();
    let _ = breaker.guard(|| bus.now(), bus.failing(DELIVERY_STALL_THRESHOLD * 5));
    let ended = bus.now();

    bus.clock
        .set(ended + DELIVERY_FAILURE_WINDOW - Duration::from_millis(500));

    assert_eq!(
        breaker.guard(|| bus.now(), bus.answering()),
        Err(NotificationError::ServerSilent)
    );
    assert_eq!(bus.calls.get(), 1);
}

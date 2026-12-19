// SPDX-License-Identifier: GPL-3.0-or-later
//! Drives a session driver until a condition holds, waiting on what the driver itself offers: its
//! wake descriptor (an event arrived) and its next deadline (a paced redial is due), as the app's
//! loop does. Nothing here sleeps.
#![allow(dead_code, reason = "each test binary uses its own part")]

use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::registry::{BackendEvent, BackendTick, SessionDriver};

/// Blocks until `driver` has work: its wake descriptor turns readable or its next deadline
/// arrives. `at_most` caps the wait for a driver that has neither yet (a loss still unnoticed).
pub fn wait_for_work(driver: &dyn SessionDriver, at_most: Duration) {
    let until_deadline = driver
        .next_deadline()
        .map(|deadline| deadline.saturating_duration_since(Instant::now()));
    let wait = until_deadline.map_or(at_most, |due| due.min(at_most));
    let fd = driver
        .wake_fd()
        .expect("a GNOME session driver has a wake descriptor");
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let wait = Timespec::try_from(wait).expect("poll timeout");
    poll(&mut fds, Some(&wait)).expect("poll the wake descriptor of the driver");
}

/// Blocks until an event the extension pushed is queued on `driver` (its wake descriptor turns
/// readable), leaving it undrained. Panics when none arrives within `timeout`.
pub fn wait_for_pushed_event(driver: &dyn SessionDriver, what: &str, timeout: Duration) {
    let fd = driver
        .wake_fd()
        .expect("a GNOME session driver has a wake descriptor");
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let timeout = Timespec::try_from(timeout).expect("poll timeout");
    let ready = poll(&mut fds, Some(&timeout)).expect("poll the wake descriptor of the driver");
    assert_eq!(ready, 1, "timed out waiting for {what}");
}

/// Ticks, waiting for work between ticks (at most `poll` each), until `done` holds for one tick
/// or `timeout` passes, keeping every tick for the assertions on the way.
pub fn tick_until(
    driver: &dyn SessionDriver,
    what: &str,
    timeout: Duration,
    poll: Duration,
    done: impl Fn(&BackendTick) -> bool,
) -> Vec<BackendTick> {
    let deadline = Instant::now() + timeout;
    let mut ticks = Vec::new();
    while Instant::now() < deadline {
        let tick = driver.tick().expect("a suspended driver still ticks");
        let finished = done(&tick);
        ticks.push(tick);
        if finished {
            return ticks;
        }
        wait_for_work(driver, poll);
    }
    panic!("timed out waiting for {what}");
}

/// Drains the events of `driver`, waiting for work between drains (at most `poll` each), until
/// `done` holds for everything seen or `timeout` passes.
pub fn events_until(
    driver: &dyn SessionDriver,
    what: &str,
    timeout: Duration,
    poll: Duration,
    done: impl Fn(&[BackendEvent]) -> bool,
) -> Vec<BackendEvent> {
    let deadline = Instant::now() + timeout;
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        seen.extend(driver.events().unwrap());
        if done(&seen) {
            return seen;
        }
        wait_for_work(driver, poll);
    }
    panic!("timed out waiting for {what}: {seen:?}");
}

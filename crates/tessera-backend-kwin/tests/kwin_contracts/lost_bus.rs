// SPDX-License-Identifier: GPL-3.0-or-later
//! The bus connection that serves the script ends while the daemon runs: the session tick serves
//! the endpoint again, leaves a name another process took meanwhile, and stops once the daemon quits.

use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_lite::future::block_on;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use tessera_backend::operation::Clock;
use tessera_backend::registry::{BackendEvent, ObservationStage, SessionDriver};
use tessera_backend_kwin::protocol::BUS_NAME;
use tessera_backend_kwin::{KWinIpcError, KWinSessionDriver};
use zbus::fdo::{RequestNameFlags, RequestNameReply};

use crate::fake_script::{Daemon, QUICK, connect_script};

/// Sleeps as the daemon's loop does, until the driver is woken or its deadline comes.
fn sleep_as_the_loop_does(driver: &dyn SessionDriver, end: Instant) {
    let until = driver.next_deadline().map_or(end, |due| due.min(end));
    let left = until.saturating_duration_since(Instant::now());
    let fd = driver.wake_fd().expect("a wake descriptor");
    let _ = poll(
        &mut [PollFd::new(&fd, PollFlags::IN)],
        Some(&Timespec::try_from(left).expect("a short wait")),
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_lost_bus_connection_is_served_again() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = connect_script();
    let first = script.open();
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));
    assert_eq!(driver.next_deadline(), None, "a served endpoint waits");

    daemon.bus.lose_connection();
    assert!(!daemon.client.is_connected());
    let tick = driver.tick().expect("a loss never fails the tick");
    let told = |event: &&BackendEvent| matches!(event, BackendEvent::SessionInvalidated { .. });
    assert_eq!(
        tick.events.iter().filter(told).count(),
        1,
        "{:?}",
        tick.events
    );
    assert!(
        tick.failures
            .iter()
            .any(|failure| failure.stage == ObservationStage::Integration)
    );

    let end = Instant::now() + QUICK.command;
    while driver.next_deadline().is_some() {
        assert!(Instant::now() < end, "nobody serves {BUS_NAME} again");
        sleep_as_the_loop_does(&driver, end);
        driver.tick().expect("a loss never fails the tick");
    }
    assert_eq!(script.open(), first + 1);
    assert!(daemon.client.is_connected());
    daemon.client.leave();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_lost_bus_connection_wakes_the_idle_loop() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));
    daemon.client.drain_wake();
    daemon.bus.lose_connection();
    let fd = driver.wake_fd().expect("a wake descriptor");
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let patience = Timespec::try_from(QUICK.command).expect("a short wait");
    assert_eq!(poll(&mut fds, Some(&patience)), Ok(1), "nothing woke it");
    daemon.client.leave();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_name_another_process_took_is_left_with_it_and_tried_again() {
    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(QUICK, clock.clone()) else {
        return;
    };
    let script = connect_script();
    let first = script.open();
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));

    // The other process waits in the queue of the bus, so it has the name before any new attempt.
    let other = block_on(zbus::Connection::session()).expect("another connection");
    let queued = block_on(other.request_name_with_flags(BUS_NAME, RequestNameFlags::empty()));
    assert!(
        matches!(queued, Ok(RequestNameReply::InQueue)),
        "{queued:?}"
    );
    daemon.bus.lose_connection();

    for wait in [0, 0, 100, 200] {
        let tick = driver.tick().expect("a held name never fails the tick");
        assert_eq!(
            tick.failures
                .iter()
                .find(|failure| failure.stage == ObservationStage::Integration)
                .map(|failure| failure.detail.clone()),
            Some(KWinIpcError::NameTaken.to_string())
        );
        let wait = Duration::from_millis(wait);
        assert_eq!(driver.next_deadline(), Some(clock.now() + wait));
        clock.advance(wait);
    }
    assert!(
        block_on(other.release_name(BUS_NAME)).expect("the bus answers"),
        "the other process still had the name"
    );

    driver.tick().expect("the attempt that finds the name free");
    assert_eq!(driver.next_deadline(), None);
    assert_eq!(script.open(), first + 1);
    daemon.client.leave();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_daemon_that_quits_does_not_serve_again() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));
    daemon.client.leave();
    daemon.bus.lose_connection();
    assert_eq!(driver.next_deadline(), None);
    driver.tick().expect("a quit never fails the tick");
    assert!(!daemon.client.serves_endpoint());
}

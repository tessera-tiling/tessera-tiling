// SPDX-License-Identifier: GPL-3.0-or-later
//! A trusted session whose Accessibility read fails for every other app reports it: an empty
//! inventory is otherwise indistinguishable from a desktop with no windows.

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use tessera_backend::ObservationStage;
use tessera_backend::registry::SessionDriver;
use tessera_backend_macos::MacOsAxSession;
use tessera_backend_macos::mock::MockAxClient;
use tessera_backend_test_support::FakeClock;

fn stages(session: &MacOsAxSession<MockAxClient>) -> Vec<ObservationStage> {
    session
        .tick()
        .expect("tick")
        .failures
        .iter()
        .map(|failure| failure.stage)
        .collect()
}

#[test]
fn a_trusted_session_that_reads_no_other_app_says_so_until_a_read_succeeds() {
    let client = Arc::new(MockAxClient::observable());
    client.set_foreign_windows_unreadable(true);
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());

    let first = session.tick().expect("first");
    assert!(first.snapshot.is_some(), "the inventory is still read");
    assert_eq!(
        first
            .failures
            .iter()
            .map(|failure| failure.stage)
            .collect::<Vec<_>>(),
        [ObservationStage::WindowList]
    );
    assert!(first.failures[0].detail.is_empty());

    // An idle tick reads nothing, yet the state stays: the window opens on it any time.
    let idle = session.tick().expect("idle");
    assert!(idle.snapshot.is_none());
    assert_eq!(
        idle.failures
            .iter()
            .map(|failure| failure.stage)
            .collect::<Vec<_>>(),
        [ObservationStage::WindowList]
    );

    // The next inventory that reads an app clears it.
    client.set_foreign_windows_unreadable(false);
    clock.advance(Duration::from_secs(3));
    let heartbeat = common::tick_until_snapshot(&session);
    assert!(heartbeat.snapshot.is_some());
    assert!(heartbeat.failures.is_empty(), "{:?}", heartbeat.failures);
    assert!(stages(&session).is_empty());
}

#[test]
fn a_session_without_trust_leaves_the_permission_to_say_it() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(false);
    client.set_foreign_windows_unreadable(true);
    let session = MacOsAxSession::new(client);

    assert!(stages(&session).is_empty());
}

#[test]
fn a_session_that_reads_every_app_reports_nothing() {
    let session = MacOsAxSession::new(Arc::new(MockAxClient::new()));

    assert!(stages(&session).is_empty());
}

#[cfg(target_os = "macos")]
#[test]
fn a_hung_app_is_not_read_again_until_backoff_expires_and_then_can_recover() {
    use std::cell::Cell;

    use tessera_backend_macos::error::AxError;

    // Default construction and injected reads never contact the live AX server.
    let (client, clock) = client();
    let reads = Cell::new(0);
    let hung = || -> Result<(), AxError> {
        reads.set(reads.get() + 1);
        Err(AxError::CannotComplete)
    };
    assert_eq!(
        client.read_application(7, hung),
        Err(AxError::CannotComplete)
    );
    // Cumulative offsets 1, 16, 100, 1000 and 4999 ms after the first failure.
    for millis in [1, 15, 84, 900, 3999] {
        clock.advance(Duration::from_millis(millis));
        assert_eq!(
            client.read_application(7, hung),
            Err(AxError::CannotComplete)
        );
    }
    assert_eq!(reads.get(), 1, "polls must not repeat IPC to a hung app");
    assert_eq!(client.read_application(8, || Ok(8)), Ok(8));
    clock.advance(Duration::from_millis(1));
    assert_eq!(client.read_application(7, || Ok(7)), Ok(7));
    assert_eq!(
        client.read_application(7, || Ok(9)),
        Ok(9),
        "successful retry clears the unreadable state"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn an_answer_clears_the_backoff_so_the_next_read_is_allowed_at_once() {
    use tessera_backend_macos::client::AX_APP_READ_POLICY;
    use tessera_backend_macos::error::AxError;

    let (client, clock) = client();
    let hung = || -> Result<(), AxError> { Err(AxError::CannotComplete) };
    let _ = client.read_application(3, hung);
    clock.advance(AX_APP_READ_POLICY.base);
    let _ = client.read_application(3, hung); // second failure: the window doubles
    clock.advance(AX_APP_READ_POLICY.base * 2);
    assert_eq!(client.read_application(3, || Ok(1)), Ok(1));
    // Count is zero: no deadline remains, even at the same instant.
    assert_eq!(client.read_application(3, || Ok(2)), Ok(2));
}

#[cfg(target_os = "macos")]
#[test]
fn repeated_timeouts_back_off_for_longer_and_a_new_pid_starts_over() {
    use tessera_backend_macos::client::{AX_APP_READ_POLICY, SystemAxClient};
    use tessera_backend_macos::error::AxError;

    let (client, clock) = client();
    let hung = || -> Result<(), AxError> { Err(AxError::CannotComplete) };
    // Whether a read at the clock's current time reaches the app.
    let probe = |client: &SystemAxClient, pid: u32| {
        let mut queried = false;
        let _ = client.read_application(pid, || {
            queried = true;
            Ok(())
        });
        queried
    };

    let (base, step) = (AX_APP_READ_POLICY.base, Duration::from_secs(1));
    // First timeout: one base. Second timeout, right after the first retry: twice that.
    let _ = client.read_application(7, hung);
    clock.advance(base);
    let _ = client.read_application(7, hung);
    clock.advance(base * 2 - step);
    assert!(!probe(&client, 7), "second backoff is longer");
    clock.advance(step);
    let _ = client.read_application(7, hung);
    clock.advance(base * 4 - step);
    assert!(!probe(&client, 7), "third backoff is longer again");
    // The interval is capped, so an app that never answers is still retried.
    clock.advance(step);
    for _ in 0..12 {
        clock.advance(Duration::from_secs(3600));
        let _ = client.read_application(7, hung);
    }
    clock.advance(AX_APP_READ_POLICY.max + step);
    assert!(probe(&client, 7), "backoff is capped at the policy's max");

    // A relaunched app has a new pid and is queried at once.
    let _ = client.read_application(9, hung);
    assert!(probe(&client, 10), "new pid is not backed off");

    // An answer resets the interval to the first step.
    let _ = client.read_application(11, hung);
    clock.advance(base);
    let _ = client.read_application(11, hung);
    clock.advance(base * 2);
    assert!(probe(&client, 11), "retry after the second step answers");
    let _ = client.read_application(11, hung);
    clock.advance(base);
    assert!(
        probe(&client, 11),
        "after an answer the next timeout backs off one base again"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn an_untracked_apps_first_window_list_read_gets_the_default_budget_not_the_scan_one() {
    use std::cell::Cell;

    let (client, _clock) = client();
    let budget = Cell::new(0.0_f32);
    let record = |seconds: f32| {
        budget.set(seconds);
        Ok(())
    };

    client.read_app_windows(7, record).expect("first read");
    assert!(
        (budget.get() - 1.0).abs() < f32::EPSILON,
        "first read budget {}",
        budget.get()
    );

    client.read_app_windows(7, record).expect("tracked read");
    assert!(
        (budget.get() - 0.25).abs() < f32::EPSILON,
        "tracked read budget {}",
        budget.get()
    );

    client.read_app_windows(8, record).expect("other app");
    assert!((budget.get() - 1.0).abs() < f32::EPSILON);
}

#[cfg(target_os = "macos")]
#[test]
fn an_app_that_fails_once_then_answers_is_listed_after_one_retry_with_the_default_budget() {
    use tessera_backend_macos::error::AxError;

    let (client, clock) = client();

    assert_eq!(
        client.read_app_windows(7, |_| Err::<u8, _>(AxError::CannotComplete)),
        Err(AxError::CannotComplete)
    );
    clock.advance(Duration::from_secs(6));
    let mut seen = 0.0_f32;
    let retry = client.read_app_windows(7, |seconds| {
        seen = seconds;
        Ok(3_u8)
    });
    assert_eq!(retry, Ok(3));
    assert!((seen - 1.0).abs() < f32::EPSILON, "retry budget {seen}");
}

/// A client on a hand-moved clock: no sleeping, no live AX server.
#[cfg(target_os = "macos")]
fn client() -> (tessera_backend_macos::client::SystemAxClient, FakeClock) {
    let clock = FakeClock::new();
    let client = tessera_backend_macos::client::SystemAxClient::default()
        .with_clock(Arc::new(clock.clone()));
    (client, clock)
}

/// An unreadable window stays held (last known state, never judged) until
/// exactly `STALE_HOLD_LIMIT`, then releases with one `WindowRead` failure.
#[test]
fn unreadable_window_is_held_until_ten_seconds_then_released_once() {
    use tessera_backend::WindowId;
    use tessera_core::ops::STALE_HOLD_LIMIT;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    let id = WindowId::new(7);
    client.set_window_read_failing(id, true);

    assert!(session.held_windows().contains(&id), "held at t=0");
    clock.advance(STALE_HOLD_LIMIT - Duration::from_millis(1));
    assert!(
        session.held_windows().contains(&id),
        "held just before the limit"
    );
    let before = session.tick().expect("tick before the deadline");
    assert!(
        before
            .failures
            .iter()
            .all(|failure| failure.stage != ObservationStage::WindowRead),
        "no frame judgment before the deadline: {:?}",
        before.failures
    );
    clock.advance(Duration::from_millis(1));
    assert!(
        !session.held_windows().contains(&id),
        "released at the limit"
    );
    let at = session.tick().expect("tick at the deadline");
    let released: Vec<_> = at
        .failures
        .iter()
        .filter(|failure| failure.stage == ObservationStage::WindowRead)
        .collect();
    assert_eq!(released.len(), 1, "one release failure: {:?}", at.failures);
    assert_eq!(released[0].detail, id.raw().to_string());
}

/// A successful read before the deadline resets the hold, so a later
/// independent failure warns once again.
#[test]
fn successful_window_read_resets_unreadable_warning_state() {
    use tessera_backend::WindowId;
    use tessera_core::ops::STALE_HOLD_LIMIT;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    let id = WindowId::new(7);
    client.set_window_read_failing(id, true);
    assert!(session.held_windows().contains(&id));

    // Recovery before the deadline clears the failure count.
    client.set_window_read_failing(id, false);
    let _ = session.tick().expect("recovery tick");
    assert!(
        !session.held_windows().contains(&id),
        "recovered window is not held"
    );

    // A later independent failure starts a fresh hold with its own release.
    client.set_window_read_failing(id, true);
    assert!(session.held_windows().contains(&id), "fresh hold");
    clock.advance(STALE_HOLD_LIMIT);
    assert!(
        !session.held_windows().contains(&id),
        "fresh hold releases at the limit"
    );
    let at = session.tick().expect("tick at the fresh deadline");
    assert_eq!(
        at.failures
            .iter()
            .filter(|failure| failure.stage == ObservationStage::WindowRead)
            .count(),
        1,
        "fresh failure warns once again: {:?}",
        at.failures
    );
}

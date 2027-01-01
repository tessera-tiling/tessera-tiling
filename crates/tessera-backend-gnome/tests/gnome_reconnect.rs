// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Reconnection of the GNOME session driver across a Shell restart, against a fake extension on
//! a real unix socket: while the extension is gone the driver suspends (no snapshot, no phantom
//! window, every operation unavailable, a diagnostic every tick), and once a new extension
//! listens under a new epoch it redials by itself and observes the new session.

use crate::support;

use std::time::{Duration, Instant};

use support::MockPeerVerifier;
use support::tick::{tick_until, wait_for_work};
use tessera_backend::registry::{BackendEvent, BackendFactory, ObservationStage};
use tessera_backend::{SessionInvalidation, facets::Snapshot};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector, Redialer};
use tessera_backend_gnome::doubles::fake_shell::{Dir, FakeShell};
use tessera_core::backoff::MAX_COOLDOWN;

const UID: u32 = 1000;
const VERIFIER: MockPeerVerifier = MockPeerVerifier { reported_uid: UID };
const SETTLE: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(10);

fn windows(snapshot: &Snapshot) -> Vec<u64> {
    snapshot.windows.iter().map(|w| w.window.raw()).collect()
}

#[test]
fn a_restarted_shell_suspends_the_driver_and_a_new_epoch_resumes_it_with_the_observed_state() {
    let dir = Dir::new("restart");
    let first = FakeShell::start(&dir, 10);
    let connector = GnomeConnector::new(dir.socket(), UID);
    let adapter = GnomeWaylandAdapter::new().with_redial(Redialer::new(
        GnomeConnector::new(dir.socket(), UID),
        VERIFIER,
    ));
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        assert!(matches!(
            connector.connect(&mut client, &VERIFIER),
            ConnectorState::Connected { .. }
        ));
    }
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).unwrap();

    let tick = driver.tick().unwrap();
    assert_eq!(windows(&tick.snapshot.expect("a snapshot")), [10]);
    assert!(tick.failures.is_empty());

    // The Shell dies.
    let before = adapter.client().lock().unwrap().epoch();
    first.crash();

    let suspended = tick_until(
        &*driver,
        "the driver to report the suspension",
        SETTLE,
        POLL,
        |tick| {
            tick.failures
                .iter()
                .any(|failure| failure.stage == ObservationStage::Integration)
        },
    );
    assert!(
        suspended.iter().all(|tick| tick.snapshot.is_none()),
        "no window may be observed while the extension is gone"
    );
    assert!(
        suspended
            .iter()
            .flat_map(|tick| &tick.events)
            .any(|event| matches!(
                event,
                BackendEvent::SessionInvalidated {
                    reason: SessionInvalidation::IntegrationLost,
                    ..
                }
            )),
        "the app must be told the session is gone so it stops dispatching"
    );
    assert!(
        suspended
            .iter()
            .flat_map(|tick| &tick.failures)
            .all(|failure| failure.stage != ObservationStage::Snapshot),
        "a suspension is not an inventory failure: those end the daemon after a streak"
    );
    // A further tick while still down repeats the diagnostic and invents nothing.
    let again = driver.tick().unwrap();
    assert!(again.snapshot.is_none());
    assert!(
        again
            .failures
            .iter()
            .any(|failure| failure.stage == ObservationStage::Integration),
        "{again:?}"
    );

    assert!(driver.geometry_request().is_none());
    assert!(!adapter.probe().is_available());

    // A new Shell comes up under a new epoch with another window: the driver redials by itself.
    let second = FakeShell::start(&dir, 20);
    let resumed = tick_until(&*driver, "the driver to resume", SETTLE, POLL, |tick| {
        tick.snapshot.is_some()
    });
    let last = resumed.last().unwrap();
    assert_eq!(
        windows(last.snapshot.as_ref().unwrap()),
        [20],
        "the state is read again, the old window is gone"
    );
    assert!(last.failures.is_empty(), "{last:?}");
    assert!(
        adapter.client().lock().unwrap().epoch() > before,
        "a new epoch"
    );
    assert!(adapter.probe().is_available());
    assert!(driver.geometry_request().is_some());
    // The session is released for dispatching after the snapshot of the new epoch.
    let released = tick_until(&*driver, "the session release", SETTLE, POLL, |tick| {
        tick.events
            .iter()
            .any(|event| matches!(event, BackendEvent::SnapshotReady { .. }))
    });
    assert_eq!(
        windows(released.last().unwrap().snapshot.as_ref().unwrap()),
        [20]
    );
    drop(driver);
    drop(adapter);
    second.crash();
}

/// A drag cut short by the Shell going away leaves no window held: the drag-ended that would
/// release it can never come.
#[test]
fn a_lost_shell_releases_the_window_a_drag_was_holding() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tessera_backend_bridge::WireRect;
    use tessera_backend_gnome::doubles::fake_shell::{Serving, one_window_page};
    use tessera_backend_gnome::doubles::peer::ack_for_epoch;
    use tessera_backend_gnome::protocol::{GnomeCommand, GnomeEvent};
    use tessera_backend_gnome::transport::write_frame;

    let dir = Dir::new("held");
    let drag = Arc::new(AtomicBool::new(false));
    let pushed = Arc::clone(&drag);
    let session = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let session_push = Arc::clone(&session);
    let shell = Serving::start(
        &dir,
        move |stream| {
            if pushed.swap(false, Ordering::SeqCst) {
                let began = GnomeEvent::WindowDragBegan {
                    seq: 1,
                    epoch: session_push.load(Ordering::SeqCst),
                    window_id: 10,
                    frame: WireRect::new(10, 20, 300, 200),
                };
                write_frame(stream, &serde_json::to_vec(&began).unwrap()).unwrap();
            }
        },
        move |command| {
            Some(match command {
                GnomeCommand::Handshake(hello) => {
                    session.store(hello.session_epoch, Ordering::SeqCst);
                    {
                        let proposed = hello.session_epoch;
                        ack_for_epoch(hello, proposed)
                    }
                }
                _ => one_window_page(session.load(Ordering::SeqCst), 10),
            })
        },
    );
    let adapter = GnomeWaylandAdapter::new().with_redial(Redialer::new(
        GnomeConnector::new(dir.socket(), UID),
        VERIFIER,
    ));
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        GnomeConnector::new(dir.socket(), UID).connect(&mut client, &VERIFIER);
    }
    let probe = adapter.probe();
    let driver = adapter.open(&probe).unwrap();
    assert!(driver.tick().unwrap().snapshot.is_some());

    drag.store(true, Ordering::SeqCst);
    let deadline = Instant::now() + SETTLE;
    while driver.held_windows().is_empty() {
        assert!(Instant::now() < deadline, "the drag was never held");
        driver.tick().unwrap();
        if driver.held_windows().is_empty() {
            wait_for_work(&*driver, deadline.saturating_duration_since(Instant::now()));
        }
    }
    shell.crash();
    tick_until(&*driver, "the suspension", SETTLE, POLL, |tick| {
        !tick.failures.is_empty()
    });
    assert!(driver.held_windows().is_empty());
}

#[test]
fn the_backend_session_finds_an_extension_the_one_dial_could_not_reach() {
    let dir = Dir::new("late");
    let adapter = GnomeWaylandAdapter::new().with_redial(Redialer::new(
        GnomeConnector::new(dir.socket(), UID),
        VERIFIER,
    ));
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        let state = GnomeConnector::new(dir.socket(), UID).connect(&mut client, &VERIFIER);
        assert!(
            matches!(state, ConnectorState::Unavailable { .. }),
            "nothing listens, so the one dial reports the failure: {state:?}"
        );
    }
    let driver = adapter
        .open_inspection()
        .expect("the unreachable path opens without a probe");

    tick_until(
        &*driver,
        "the outage to be reported",
        SETTLE,
        POLL,
        |tick| !tick.failures.is_empty(),
    );
    let shell = FakeShell::start(&dir, 10);
    let resumed = tick_until(
        &*driver,
        "the session to find the late extension",
        SETTLE,
        POLL,
        |tick| tick.snapshot.is_some(),
    );
    assert_eq!(
        windows(resumed.last().unwrap().snapshot.as_ref().unwrap()),
        [10],
        "the ticks of the session, not a loop in the connector, found it"
    );
    assert!(adapter.client().lock().unwrap().is_connected());
    drop(driver);
    shell.crash();
}

/// The redial is paced by the caller's clock: no dial before the circuit admits it, the delay
/// doubles from the core's base up to its cap and stays there, and a socket appearing late is
/// still found.
#[test]
fn the_redial_backs_off_up_to_the_cap_and_never_gives_up() {
    use tessera_backend::link::Redial;
    use tessera_backend_gnome::client::GnomeIpcClient;

    let dir = Dir::new("backoff");
    let redialer = Redialer::new(GnomeConnector::new(dir.socket(), UID), VERIFIER);
    let mut client = GnomeIpcClient::new();
    let ms = Duration::from_millis;
    let retry_in = |redial: Redial<u64>| match redial {
        Redial::Down { retry_in, .. } => retry_in,
        Redial::Connected(_) => panic!("no extension is listening"),
    };
    let clock = tessera_backend_test_support::FakeClock::new();
    // The first failures pass free; the circuit opens on the threshold and paces every dial after.
    assert_eq!(retry_in(redialer.redial(&mut client, &clock)), ms(0));
    assert_eq!(retry_in(redialer.redial(&mut client, &clock)), ms(0));
    assert_eq!(
        retry_in(redialer.redial(&mut client, &clock)),
        tessera_core::backoff::BASE_COOLDOWN
    );
    // Too soon: nothing is dialed, the remaining wait is reported.
    clock.advance(ms(50));
    assert_eq!(
        retry_in(redialer.redial(&mut client, &clock)),
        tessera_core::backoff::BASE_COOLDOWN - ms(50)
    );
    let mut expected = tessera_core::backoff::BASE_COOLDOWN.saturating_mul(2);
    for _ in 0..tessera_core::backoff::FREE_FAILURES + 4 {
        clock.advance(ms(10000));
        assert_eq!(retry_in(redialer.redial(&mut client, &clock)), expected);
        expected = expected
            .saturating_mul(2)
            .min(tessera_core::backoff::MAX_COOLDOWN);
    }

    let shell = FakeShell::start(&dir, 30);
    clock.advance(ms(10000));
    assert_eq!(
        redialer.redial(&mut client, &clock),
        Redial::Connected(client.epoch())
    );
    assert!(client.is_connected());
    drop(client);
    shell.crash();
}

/// A Shell that stopped answering holds a dial for the limit of one dial, whether it falls silent
/// before the greeting or before the snapshot.
#[test]
fn a_silent_shell_holds_a_redial_no_longer_than_the_dial_limit() {
    use tessera_backend::link::Redial;
    use tessera_backend::timing::LINK_DIAL_LIMIT;
    use tessera_backend_gnome::client::GnomeIpcClient;
    use tessera_backend_gnome::doubles::fake_shell::Serving;
    use tessera_backend_gnome::doubles::peer::ack_for_epoch;
    use tessera_backend_gnome::error::GnomeIpcError;
    use tessera_backend_gnome::protocol::GnomeCommand;

    for greets in [false, true] {
        let dir = Dir::new("silent");
        let shell = Serving::start(
            &dir,
            |_| {},
            move |command| match command {
                GnomeCommand::Handshake(hello) if greets => {
                    let epoch = hello.session_epoch;
                    Some(ack_for_epoch(hello, epoch))
                }
                _ => None,
            },
        );
        let redialer = Redialer::new(GnomeConnector::new(dir.socket(), UID), VERIFIER);
        let mut client = GnomeIpcClient::new();
        let clock = tessera_backend_test_support::FakeClock::new();
        let begun = Instant::now();
        let redial = redialer.redial(&mut client, &clock);
        let held = begun.elapsed();
        assert_eq!(
            redial,
            Redial::Down {
                detail: GnomeIpcError::Timeout.to_string(),
                retry_in: Duration::ZERO,
            }
        );
        assert!(
            held < LINK_DIAL_LIMIT * 2,
            "a silent Shell held the tick for {held:?}"
        );
        assert!(!client.is_connected());
        shell.crash();
    }
}

/// A Shell that hangs accepts nobody: a dial that finds its queue full fails at once.
#[test]
fn a_full_queue_of_the_shell_does_not_hold_a_redial() {
    use std::os::unix::net::UnixStream;
    use tessera_backend::link::Redial;
    use tessera_backend_gnome::client::GnomeIpcClient;

    let dir = Dir::new("queue");
    let listener = tessera_backend_gnome::doubles::fake_shell::bind(&dir, 0o600);
    rustix::net::listen(&listener, 0).unwrap();
    let _queued = UnixStream::connect(dir.socket()).unwrap();
    let redialer = Redialer::new(GnomeConnector::new(dir.socket(), UID), VERIFIER);
    let mut client = GnomeIpcClient::new();
    let clock = tessera_backend_test_support::FakeClock::new();
    let Redial::Down { detail, .. } = redialer.redial(&mut client, &clock) else {
        panic!("nobody accepts the connection");
    };
    assert!(
        detail.starts_with("cannot reach the extension socket"),
        "{detail}"
    );
}

/// While the extension is gone the session's deadline is the instant the dialer may try again, so
/// the caller wakes at the backoff and not at its heartbeat; a live session has none.
#[test]
fn a_suspended_session_wakes_at_the_instant_the_dialer_may_retry() {
    let dir = Dir::new("deadline");
    let first = FakeShell::start(&dir, 10);
    let adapter = GnomeWaylandAdapter::new().with_redial(Redialer::new(
        GnomeConnector::new(dir.socket(), UID),
        VERIFIER,
    ));
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        GnomeConnector::new(dir.socket(), UID).connect(&mut client, &VERIFIER);
    }
    let probe = adapter.probe();
    let driver = adapter.open(&probe).unwrap();
    assert!(driver.tick().unwrap().snapshot.is_some());
    assert_eq!(
        driver.next_deadline(),
        None,
        "a live session has no deadline"
    );

    first.crash();
    // The wake follows the dialer's circuit: once it opens, the deadline is the retry instant.
    tick_until(
        &*driver,
        "the dialer's circuit to open",
        SETTLE,
        POLL,
        |_| driver.next_deadline().is_some(),
    );
    let after = Instant::now();
    let deadline = driver
        .next_deadline()
        .expect("an open circuit must expose when the dialer may retry");
    assert!(
        deadline <= after + MAX_COOLDOWN,
        "the deadline is the backoff instant, never later than the cap"
    );

    let second = FakeShell::start(&dir, 20);
    tick_until(&*driver, "the driver to resume", SETTLE, POLL, |tick| {
        tick.snapshot.is_some()
    });
    assert_eq!(
        driver.next_deadline(),
        None,
        "a reconnected session has no deadline"
    );
    drop(driver);
    drop(adapter);
    second.crash();
}

/// A Shell that died and was replaced at once: the first redial wins, and the app is still told
/// the session of the old epoch is gone (it must resync), instead of seeing only a new snapshot.
#[test]
fn a_loss_is_reported_even_when_the_first_redial_succeeds() {
    let dir = Dir::new("instant-return");
    let first = FakeShell::start(&dir, 10);
    let adapter = GnomeWaylandAdapter::new().with_redial(Redialer::new(
        GnomeConnector::new(dir.socket(), UID),
        VERIFIER,
    ));
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        assert!(matches!(
            GnomeConnector::new(dir.socket(), UID).connect(&mut client, &VERIFIER),
            ConnectorState::Connected { .. }
        ));
    }
    let probe = adapter.probe();
    let driver = adapter.open(&probe).unwrap();
    assert!(driver.tick().unwrap().snapshot.is_some());

    let before = adapter.client().lock().unwrap().epoch();
    first.crash();
    let second = FakeShell::start(&dir, 20);
    // The driver learns of the loss when it drains the link; wait for that to have happened.
    let deadline = Instant::now() + SETTLE;
    while adapter.client().lock().unwrap().is_connected() {
        assert!(Instant::now() < deadline, "the loss was never noticed");
        let _ = adapter.client().lock().unwrap().drain_events();
        wait_for_work(&*driver, POLL);
    }

    let tick = driver.tick().unwrap();
    assert!(
        adapter.client().lock().unwrap().epoch() > before,
        "redialed at once"
    );
    assert!(
        tick.events.iter().any(|event| matches!(
            event,
            BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::IntegrationLost,
                ..
            }
        )),
        "{tick:?}"
    );
    assert_eq!(
        windows(tick.snapshot.as_ref().expect("the new session")),
        [20]
    );
    drop(driver);
    drop(adapter);
    second.crash();
}

/// What a test subscriber saw: `LEVEL message field=value ...`, one entry per event.
#[derive(Clone, Default)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

impl tracing::Subscriber for Captured {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        struct Text(String);
        impl tracing::field::Visit for Text {
            fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
                self.0.push_str(&format!(" {}={value:?}", field.name()));
            }
        }
        let mut text = Text(format!("{}", event.metadata().level()));
        event.record(&mut text);
        self.0.lock().unwrap().push(text.0);
    }
}

/// The global default of this binary: every callsite enabled on every thread, nothing kept.
struct Sink;

impl tracing::Subscriber for Sink {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, _: &tracing::Event<'_>) {}
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// The first failed redial is logged once with its cause, the following ones are not (a long
/// outage must not flood the log), and the return of the extension is logged with its epoch.
#[test]
fn the_loss_and_the_return_of_the_extension_are_each_logged_once() {
    let dir = Dir::new("logged");
    let first = FakeShell::start(&dir, 10);
    let adapter = GnomeWaylandAdapter::new().with_redial(Redialer::new(
        GnomeConnector::new(dir.socket(), UID),
        VERIFIER,
    ));
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        GnomeConnector::new(dir.socket(), UID).connect(&mut client, &VERIFIER);
    }
    let probe = adapter.probe();
    let driver = adapter.open(&probe).unwrap();
    assert!(driver.tick().unwrap().snapshot.is_some());

    // The warning's callsite (`tessera_backend::trace`) is shared by every test of this binary.
    // With only the scoped subscriber below registered, a sibling test thread that hits it first
    // caches it as disabled against its own empty default, and this thread never sees the event.
    // A global sink enables it for every thread.
    let _ = tracing::subscriber::set_global_default(Sink);
    let captured = Captured::default();
    let _guard = tracing::subscriber::set_default(captured.clone());
    first.crash();
    // The tick that first finds the link gone may still fail the snapshot read, because the
    // reader thread flags the peer's EOF only after the events were drained. Only the dial's
    // own `Integration` failure carries the cause the warning logs.
    let down = tick_until(&*driver, "the suspension", SETTLE, POLL, |tick| {
        tick.failures
            .iter()
            .any(|failure| failure.stage == ObservationStage::Integration)
    });
    let detail = &down
        .last()
        .unwrap()
        .failures
        .iter()
        .find(|failure| failure.stage == ObservationStage::Integration)
        .unwrap()
        .detail;
    // The dialer has no deadline for its first free failures (`next_deadline` is `None`), so a
    // wait capped at SETTLE would idle the whole cap; POLL bounds each round, and a round that
    // has a deadline still wakes at the instant the dialer may retry.
    for _ in 0..5 {
        wait_for_work(&*driver, POLL);
        driver.tick().unwrap();
    }
    let lost: Vec<String> = captured
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|line| line.contains("extension is gone"))
        .cloned()
        .collect();
    assert_eq!(lost.len(), 1, "{lost:?}");
    assert!(lost[0].starts_with("WARN"), "{lost:?}");
    assert!(
        lost[0].contains(detail.as_str()),
        "{lost:?} without {detail:?}"
    );

    let second = FakeShell::start(&dir, 20);
    tick_until(&*driver, "the driver to resume", SETTLE, POLL, |tick| {
        tick.snapshot.is_some()
    });
    let back: Vec<String> = captured
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|line| line.contains("extension is back"))
        .cloned()
        .collect();
    assert_eq!(back.len(), 1, "{back:?}");
    assert!(
        back[0].starts_with("INFO") && back[0].contains("epoch="),
        "{back:?}"
    );
    drop(driver);
    drop(adapter);
    second.crash();
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The window inventory of an observed session is read by a worker, never by `tick`, and a
//! burst of notifications is one read.

use crate::common;

use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, ThreadId};
use std::time::{Duration, Instant};

use tessera_backend::WindowId;
use tessera_backend::registry::{BackendEvent, BackendTick, SessionDriver};
use tessera_backend_macos::client::ScreenWindow;
use tessera_backend_macos::mock::MockAxClient;
use tessera_backend_macos::{AxNotification, MacOsAxSession};
use tessera_backend_test_support::FakeClock;
use tessera_core::geometry::Rect;

#[derive(Default)]
struct Counts {
    started: usize,
    finished: usize,
    gate_open: bool,
    threads: Vec<ThreadId>,
}

/// A mock whose window enumeration records its thread and waits while the gate is shut.
struct Probe {
    inner: MockAxClient,
    counts: Arc<Mutex<Counts>>,
    changed: Arc<Condvar>,
}

impl Probe {
    fn new() -> Arc<Self> {
        let inner = MockAxClient::observable();
        inner.add_window(common::window(1, Rect::new(0, 0, 800, 600).expect("rect")));
        let counts = Arc::new(Mutex::new(Counts {
            gate_open: true,
            ..Counts::default()
        }));
        let changed = Arc::new(Condvar::new());
        let (hook_counts, hook_changed) = (counts.clone(), changed.clone());
        inner.set_windows_hook(move |read| {
            {
                let mut counts = hook_counts.lock().expect("counts");
                counts.threads.push(thread::current().id());
                counts.started += 1;
            }
            hook_changed.notify_all();
            // The list is taken before the wait: an in-flight read keeps what it saw.
            let listed = read();
            let mut counts = hook_counts.lock().expect("counts");
            while !counts.gate_open {
                counts = hook_changed.wait(counts).expect("counts");
            }
            counts.finished += 1;
            drop(counts);
            hook_changed.notify_all();
            listed
        });
        Arc::new(Self {
            inner,
            counts,
            changed,
        })
    }

    fn set_gate(&self, open: bool) {
        self.counts.lock().expect("counts").gate_open = open;
        self.changed.notify_all();
    }

    fn started(&self) -> usize {
        self.counts.lock().expect("counts").started
    }

    /// Waits until `reached` holds of the counts; whether it did within `limit`.
    fn wait(&self, limit: Duration, reached: impl Fn(&Counts) -> bool) -> bool {
        let guard = self.counts.lock().expect("counts");
        let (guard, _) = self
            .changed
            .wait_timeout_while(guard, limit, |counts| !reached(counts))
            .expect("counts");
        reached(&guard)
    }

    fn wait_started(&self, n: usize) {
        assert!(
            self.wait(Duration::from_secs(5), |c| c.started >= n),
            "the worker never started read {n}"
        );
    }

    fn wait_finished(&self, n: usize) {
        assert!(
            self.wait(Duration::from_secs(5), |c| c.finished >= n),
            "read {n} never finished"
        );
    }
}

#[test]
fn a_burst_of_notifications_is_one_read_and_tick_reads_nothing() {
    let probe = Probe::new();
    let session =
        MacOsAxSession::with_clock(Arc::new(probe.inner.clone()), Arc::new(FakeClock::new()));
    let caller = thread::current().id();
    let seeded = probe.started();

    // The first notification starts a read that stays in flight; the rest of the burst
    // arrives meanwhile and asks for the same single follow-up read.
    probe.set_gate(false);
    let title = AxNotification::WindowMetadataChanged(WindowId::new(1));
    probe.inner.emit(title);
    probe.wait_started(seeded + 1);
    for _ in 0..49 {
        probe.inner.emit(title);
    }

    // The read is stuck inside AX: a tick on this thread must still return.
    let tick: BackendTick = session.tick().expect("tick while the read is in flight");
    assert_eq!(probe.started(), seeded + 1, "tick reads nothing");
    assert!(
        !tick.events.is_empty(),
        "the burst's events still reach the tick"
    );

    probe.set_gate(true);
    probe.wait_finished(seeded + 2);
    let published = common::tick_until_snapshot(&session);
    assert_eq!(published.snapshot.expect("snapshot").windows.len(), 1);
    assert_eq!(
        probe.started(),
        seeded + 2,
        "50 notifications are one in-flight read plus one follow-up"
    );
    assert!(
        probe.counts.lock().expect("counts").threads[seeded..]
            .iter()
            .all(|thread| *thread != caller),
        "no window enumeration ran on the ticking thread"
    );
}

#[test]
fn a_list_read_before_a_window_went_is_never_published() {
    let probe = Probe::new();
    let session =
        MacOsAxSession::with_clock(Arc::new(probe.inner.clone()), Arc::new(FakeClock::new()));
    // Publish the seed so only worker reads are left.
    session.tick().expect("seed");
    let seeded = probe.started();

    probe.set_gate(false);
    probe
        .inner
        .emit(AxNotification::WindowMetadataChanged(WindowId::new(1)));
    probe.wait_started(seeded + 1);
    // The window goes while that read, which still lists it, is in flight.
    probe
        .inner
        .emit(AxNotification::WindowDestroyed(WindowId::new(1)));
    probe.inner.remove_window(WindowId::new(1));
    probe.set_gate(true);

    let published = common::tick_until_snapshot(&session);
    assert!(
        published.snapshot.expect("snapshot").windows.is_empty(),
        "the stale list never reaches the app"
    );
}

#[test]
fn a_started_app_is_listed_without_a_window_notification_or_the_idle_interval() {
    let probe = Probe::new();
    // The clock never moves: the idle read never comes due.
    let session =
        MacOsAxSession::with_clock(Arc::new(probe.inner.clone()), Arc::new(FakeClock::new()));
    session.tick().expect("seed");
    let frame = Rect::new(10, 10, 300, 200).expect("rect");
    probe.inner.add_window(common::window(2, frame));
    let idle = session.tick().expect("idle tick");
    assert!(idle.snapshot.is_none(), "nothing announced the window yet");

    probe.inner.emit(AxNotification::ApplicationsChanged);
    let listed = common::tick_until_snapshot(&session);
    let windows = listed.snapshot.expect("snapshot").windows;
    assert!(windows.iter().any(|w| w.window == WindowId::new(2)));
}

#[test]
fn a_fresh_tick_asks_for_a_read_that_a_plain_tick_does_not() {
    let probe = Probe::new();
    // The clock never moves and nothing is announced: neither owes a read.
    let session =
        MacOsAxSession::with_clock(Arc::new(probe.inner.clone()), Arc::new(FakeClock::new()));
    let caller = thread::current().id();
    session.tick().expect("seed");
    let seeded = probe.started();
    let settle = || {
        assert!(session.wait_inventory_idle(Instant::now() + Duration::from_secs(5)));
    };

    session.tick().expect("plain tick");
    settle();
    assert_eq!(probe.started(), seeded, "a plain idle tick reads nothing");

    session.tick_fresh().expect("fresh tick");
    settle();
    assert_eq!(probe.started(), seeded + 1, "a fresh tick reads once");
    assert_ne!(
        probe.counts.lock().expect("counts").threads.last(),
        Some(&caller),
        "the read stays on the worker"
    );
    assert!(common::tick_until_snapshot(&session).snapshot.is_some());
}

#[test]
fn an_inactive_session_reads_no_inventory_until_it_is_active_again() {
    let probe = Probe::new();
    let session =
        MacOsAxSession::with_clock(Arc::new(probe.inner.clone()), Arc::new(FakeClock::new()));
    session.tick().expect("seed");
    let before = probe.started();

    // A read is in flight when the session goes to the background, and one more is queued
    // behind it: the worker must drop that one instead of reading.
    probe.set_gate(false);
    probe
        .inner
        .emit(AxNotification::WindowMetadataChanged(WindowId::new(1)));
    probe.wait_started(before + 1);
    probe
        .inner
        .emit(AxNotification::WindowMetadataChanged(WindowId::new(1)));
    probe.inner.emit(AxNotification::SessionActive(false));
    for _ in 0..5 {
        probe
            .inner
            .emit(AxNotification::WindowMetadataChanged(WindowId::new(1)));
    }
    probe.set_gate(true);
    probe.wait_finished(before + 1);
    assert!(
        session.wait_inventory_idle(Instant::now() + Duration::from_secs(5)),
        "the worker never settled"
    );
    assert_eq!(
        probe.started(),
        before + 1,
        "a read ran while the session was in the background"
    );
    let seeded = probe.started();
    session.tick().expect("tick while inactive");
    assert_eq!(probe.started(), seeded, "no read from the tick either");

    // The read stays in flight until a tick has drained the return's event: a tick that
    // publishes a read together with an event owes one more read, which raced the worker
    // finishing and is not what is asserted here.
    probe.set_gate(false);
    probe.inner.emit(AxNotification::SessionActive(true));
    probe.wait_started(seeded + 1);
    let drained = session
        .tick()
        .expect("tick while the return's read is in flight");
    assert!(
        !drained.events.is_empty(),
        "the return's event reaches this tick"
    );
    probe.set_gate(true);
    probe.wait_finished(seeded + 1);
    common::tick_until_snapshot(&session);
    assert_eq!(probe.started(), seeded + 1, "the return asks for one read");
}

/// Puts a window of the listed app on screen at `frame`, rests the pointer on it, and returns
/// the events of the tick that resolves the rest.
fn rest_on(
    probe: &Probe,
    session: &MacOsAxSession<MockAxClient>,
    clock: &FakeClock,
    frame: Rect,
) -> Vec<BackendEvent> {
    probe.inner.set_screen_windows(vec![ScreenWindow {
        pid: common::window(1, frame).pid.expect("a pid"),
        frame,
    }]);
    probe.inner.set_pointer(false, frame.x() + 5, frame.y() + 5);
    session.tick().expect("the pointer moved");
    clock.advance(Duration::from_millis(100));
    session.tick().expect("the pointer rests").events
}

fn assert_no_read_on_this_thread(probe: &Probe, seeded: usize) {
    let caller = thread::current().id();
    assert!(
        probe.counts.lock().expect("counts").threads[seeded..]
            .iter()
            .all(|thread| *thread != caller),
        "the ticking thread enumerated the windows"
    );
}

fn hover_session(probe: &Probe) -> (MacOsAxSession<MockAxClient>, FakeClock) {
    let clock = FakeClock::new();
    let session =
        MacOsAxSession::with_clock(Arc::new(probe.inner.clone()), Arc::new(clock.clone()));
    session.tick().expect("seed");
    (session, clock)
}

#[test]
fn a_resting_pointer_enters_a_listed_window_without_a_read_of_its_own() {
    let probe = Probe::new();
    let (session, clock) = hover_session(&probe);
    let seeded = probe.started();

    let frame = Rect::new(0, 0, 800, 600).expect("rect");
    let entered = rest_on(&probe, &session, &clock, frame);
    assert_eq!(entered, [BackendEvent::PointerEntered(WindowId::new(1))]);
    assert_no_read_on_this_thread(&probe, seeded);
}

#[test]
fn a_resting_pointer_enters_an_unlisted_window_after_a_read_of_the_worker() {
    let probe = Probe::new();
    let (session, clock) = hover_session(&probe);
    let seeded = probe.started();

    // A window no notification announced: the last inventory does not list it.
    let frame = Rect::new(900, 0, 300, 200).expect("rect");
    probe.inner.add_window(common::window(2, frame));
    let entered = BackendEvent::PointerEntered(WindowId::new(2));
    let mut events = rest_on(&probe, &session, &clock, frame);
    if !events.contains(&entered) {
        events = common::tick_until(&session, |tick| tick.snapshot.is_some()).events;
        events.extend(session.tick().expect("after the read").events);
    }
    assert_eq!(events, [entered]);
    assert_no_read_on_this_thread(&probe, seeded);
}

#[test]
fn a_pointer_resting_on_an_unmanaged_window_asks_for_one_read() {
    let probe = Probe::new();
    let (session, clock) = hover_session(&probe);
    let seeded = probe.started();

    let frame = Rect::new(900, 0, 300, 200).expect("rect");
    assert!(rest_on(&probe, &session, &clock, frame).is_empty());
    for _ in 0..5 {
        assert!(session.wait_inventory_idle(Instant::now() + Duration::from_secs(5)));
        assert!(session.tick().expect("still resting").events.is_empty());
    }
    assert_eq!(probe.started(), seeded + 1);
}

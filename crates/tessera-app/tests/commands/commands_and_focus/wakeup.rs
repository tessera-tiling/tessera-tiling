// SPDX-License-Identifier: GPL-3.0-or-later
//! The loop wakes on backend readiness, on the session's nearest deadline and
//! on a heartbeat, instead of a fixed poll.
//!
//! A fake UI runtime records what the loop registers (`every`,
//! `register_wake`, `once_after`), and the test fires it by hand, so no main
//! loop and no clock are involved.

#[allow(unused_imports)]
use crate::commands_and_focus::common;

use std::cell::{Cell, RefCell};
use std::io::Write;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::*;
use tessera_app::platform::SignalSource;
use tessera_app::platform::wake_channel;
use tessera_app::runtime::daemon::SignalIntent;
use tessera_app::runtime::wakeup::{drive, waking_sender};
use tessera_app::wiring::{App, Clock, Input};
use tessera_backend::{BackendEvent, WindowId};
use tessera_core::WorkspaceId;
use tessera_core::commands::{Command, WorkspaceTarget};
use tessera_core::conciliation::RetryPolicy;
use tessera_core::timing::{HEARTBEAT, POLL_INTERVAL};
use tessera_ui::tray::TrayAction;

fn en() -> tessera_i18n::Localizer {
    tessera_i18n::Localizer::with_locale("en")
}

fn pt_br() -> tessera_i18n::Localizer {
    tessera_i18n::Localizer::with_locale("pt-BR")
}

/// The runtime's refusal texts. Distinct from the warning's wording, so a log that
/// contains one carries the runtime's error, not the message id.
const WATCH_RUNTIME_ERROR: &str = "descriptor watch refused by the runtime (EPERM test)";
const WAKE_RUNTIME_ERROR: &str = "wake descriptor watch refused by the runtime (EBADF test)";

/// Gives the fake backend a descriptor and returns the server's end of it.
fn connect_socket(fx: &Fixture) -> UnixStream {
    let (server, client) = UnixStream::pair().expect("socket pair");
    client.set_nonblocking(true).expect("non-blocking client");
    fx.shared
        .socket
        .set(client)
        .expect("the fake has no descriptor yet");
    server
}

/// Drives `session` on `runtime` the way the poller does, counting ticks.
fn drive_session(runtime: &FakeRuntime, session: &Rc<RefCell<App>>) -> Rc<Cell<usize>> {
    drive_session_then(runtime, session, || {})
}

/// [`drive_session`], with `after_tick` run at the end of every tick.
fn drive_session_then(
    runtime: &FakeRuntime,
    session: &Rc<RefCell<App>>,
    mut after_tick: impl FnMut() + 'static,
) -> Rc<Cell<usize>> {
    let ticks = Rc::new(Cell::new(0));
    let wake_fd = session
        .borrow()
        .wake_fd()
        .map(|fd| fd.try_clone_to_owned().expect("duplicate the wake fd"));
    let tick = {
        let session = Rc::clone(session);
        let ticks = Rc::clone(&ticks);
        move || {
            ticks.set(ticks.get() + 1);
            session.borrow_mut().handle(Input::Tick).result.unwrap();
            after_tick();
            true
        }
    };
    let deadline = {
        let session = Rc::clone(session);
        move || session.borrow().next_deadline()
    };
    drive(
        &runtime.handle(),
        wake_fd,
        None,
        tick,
        deadline,
        || None,
        &en(),
    );
    ticks
}

/// A fixture whose frames converged: the fake applies every request, and
/// two ticks leave the conciliator with nothing outstanding.
fn converged_fixture() -> Fixture {
    let mut fx = fixture(CONFIG);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.tick();
    fx.tick();
    fx
}

#[test]
fn fake_timer_remaining_distinguishes_future_and_expired() {
    let runtime = FakeRuntime::default();
    let now = Instant::now();
    runtime
        .handle()
        .timers()
        .once_after(POLL_INTERVAL, Box::new(|| {}));
    assert!(runtime.armed_at(now) > Duration::ZERO);
    assert_eq!(
        runtime.armed_at(now + Duration::from_secs(20)),
        Duration::ZERO
    );
}
/// A tick whose flush waited for replies read the events that reached the
/// socket meanwhile. They sit in the connection's buffer and the descriptor
/// is no longer readable, so the loop must drain again at once instead of
/// sleeping on the descriptor until the heartbeat.
#[test]
fn events_read_during_a_flush_are_not_left_in_the_buffer() {
    let fx = fixture_off_plan(CONFIG);
    let mut server = connect_socket(&fx);
    let shared = Arc::clone(&fx.shared);
    let session = Rc::new(RefCell::new(fx.session));
    let runtime = FakeRuntime::default();
    let ticks = drive_session(&runtime, &session);
    assert_eq!(
        runtime.0.borrow().readable.len(),
        1,
        "the loop watches the backend's descriptor"
    );
    shared
        .arrive_during_request
        .lock()
        .unwrap()
        .push(BackendEvent::WindowMetadataChanged(WindowId::new(2)));

    // An event reaches the socket and wakes the loop. Its tick sends a frame
    // for every window off the plan; one of those requests reads a second
    // event while it waits for its reply.
    shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowMetadataChanged(WindowId::new(1)));
    server.write_all(&[1]).unwrap();
    assert!(runtime.wait_posted(0, Duration::from_secs(2)) > 0);
    runtime.fire_readable();
    assert_eq!(ticks.get(), 1);
    assert_eq!(
        shared.buffered.lock().unwrap().len(),
        1,
        "precondition: the flush left an event in the connection's buffer"
    );
    assert_eq!(
        runtime.armed(),
        Duration::ZERO,
        "a tick that left buffered events drains again at once"
    );

    // The start timer the readiness superseded does nothing; the immediate
    // one drains.
    runtime.fire_timers();
    assert_eq!(ticks.get(), 2);
    assert!(
        shared.buffered.lock().unwrap().is_empty(),
        "the immediate drain delivered the buffered event"
    );
    assert!(
        runtime.scheduled_delay() > Duration::ZERO,
        "with the buffer empty the loop sleeps again"
    );
}

/// A debounce ends without any new event: the loop wakes at the backend's
/// deadline, not at the heartbeat, and a deadline the last tick already saw
/// does not make it spin.
#[test]
fn a_debounce_deadline_wakes_the_loop_without_events() {
    let fx = converged_fixture();
    let _server = connect_socket(&fx);
    let shared = Arc::clone(&fx.shared);
    let session = Rc::new(RefCell::new(fx.session));
    let runtime = FakeRuntime::default();
    let ticks = drive_session(&runtime, &session);
    assert_eq!(
        runtime.scheduled_delay(),
        POLL_INTERVAL,
        "the first tick runs one fixed poll after the start"
    );

    runtime.fire_timers();
    assert_eq!(
        runtime.scheduled_delay(),
        HEARTBEAT,
        "with nothing due the loop sleeps until the heartbeat"
    );

    let debounce = Duration::from_millis(30);
    *shared.next_deadline.lock().unwrap() = Some(Instant::now() + debounce);
    runtime.fire_timers();
    assert_eq!(ticks.get(), 2);
    let armed = runtime.scheduled_delay();
    assert!(
        armed > Duration::ZERO && armed <= debounce,
        "the loop wakes at the debounce deadline, armed {armed:?}"
    );

    // The deadline passed before the next tick began: that tick saw it, so
    // it is not a reason to wake again.
    *shared.next_deadline.lock().unwrap() = Some(Instant::now());
    runtime.fire_timers();
    assert_eq!(ticks.get(), 3);
    assert_eq!(
        runtime.scheduled_delay(),
        HEARTBEAT,
        "a deadline the tick already saw does not make the loop spin"
    );
    assert_eq!(
        runtime.0.borrow().readable.len(),
        1,
        "no event was needed: the descriptor never fired"
    );
}

/// A burst of readiness callbacks must not arm a timer each: the timer
/// already armed runs the tick no later than a new one would, so the runtime
/// keeps one timer instead of one per callback.
#[test]
fn a_burst_of_readiness_callbacks_arms_no_new_timer() {
    let fx = converged_fixture();
    let _server = connect_socket(&fx);
    let session = Rc::new(RefCell::new(fx.session));
    let runtime = FakeRuntime::default();
    let ticks = drive_session(&runtime, &session);

    assert_eq!(
        runtime.0.borrow().timers.len(),
        1,
        "the loop armed the poll timer"
    );
    for _ in 0..3 {
        runtime.fire_readable();
    }
    assert_eq!(ticks.get(), 3, "every readiness ran a tick");
    assert_eq!(
        runtime.0.borrow().timers.len(),
        1,
        "the burst armed no timer: the armed one runs the tick no later"
    );
}

/// A deadline earlier than the armed timer needs a new timer: the loop must
/// wake at the new deadline, not at the one it already had.
#[test]
fn an_earlier_deadline_arms_a_new_timer() {
    let fx = converged_fixture();
    let _server = connect_socket(&fx);
    let shared = Arc::clone(&fx.shared);
    let session = Rc::new(RefCell::new(fx.session));
    let runtime = FakeRuntime::default();
    let soon = Duration::from_millis(1);
    let set_deadline = Rc::new(Cell::new(false));
    // Set from inside the tick, the deadline is later than the tick's start on
    // any machine, so the loop may not take it for one the tick already saw.
    drive_session_then(&runtime, &session, {
        let (shared, set_deadline) = (Arc::clone(&shared), Rc::clone(&set_deadline));
        move || {
            if set_deadline.get() {
                *shared.next_deadline.lock().unwrap() = Some(Instant::now() + soon);
            }
        }
    });

    runtime.fire_timers();
    assert_eq!(
        runtime.scheduled_delay(),
        HEARTBEAT,
        "the loop armed the heartbeat"
    );
    set_deadline.set(true);
    runtime.fire_readable();

    assert!(
        runtime.scheduled_delay() <= soon,
        "the earlier deadline replaced the timer, armed {:?}",
        runtime.scheduled_delay()
    );
    assert_eq!(
        runtime.0.borrow().timers.len(),
        2,
        "the earlier deadline armed a timer of its own"
    );
}

/// LSP: a backend without a descriptor keeps today's fixed 16 ms poll.
#[test]
fn a_backend_without_a_wake_fd_keeps_the_fixed_poll() {
    let fx = fixture(CONFIG);
    let session = Rc::new(RefCell::new(fx.session));
    assert!(session.borrow().wake_fd().is_none());
    let runtime = FakeRuntime::default();
    drive_session(&runtime, &session);

    let registrations = runtime.0.borrow();
    assert_eq!(registrations.every, [POLL_INTERVAL]);
    assert!(registrations.readable.is_empty());
    assert!(registrations.timers.is_empty());
}

/// Runs `run` and returns the warnings `tracing` logged meanwhile.
fn captured_warnings(run: impl FnOnce()) -> String {
    capture_logs("warn", run).1
}

/// A runtime that refuses to watch the backend's descriptor.
fn refusing_runtime(error: &str) -> FakeRuntime {
    let runtime = FakeRuntime::default();
    runtime.0.borrow_mut().refuse_watch = Some(error.to_owned());
    runtime
}

/// A runtime that refuses `register_wake` (the GTK, AppKit and Win32 adapters
/// can) must not stop the loop: it falls back to the fixed poll, keeps ticking
/// on it, and stops when the tick asks to.
#[test]
fn a_refused_descriptor_watch_falls_back_to_the_fixed_poll() {
    let fx = converged_fixture();
    let _server = connect_socket(&fx);
    let session = Rc::new(RefCell::new(fx.session));
    assert!(session.borrow().wake_fd().is_some());
    let runtime = refusing_runtime("watch refused by the test");

    let ticks = drive_session(&runtime, &session);

    {
        let registrations = runtime.0.borrow();
        assert_eq!(
            registrations.every,
            [POLL_INTERVAL],
            "the fixed poll takes over"
        );
        assert!(
            registrations.timers.is_empty(),
            "no sleep timer: the loop is not driven by readiness"
        );
    }
    assert_eq!(ticks.get(), 0, "registering does not tick");

    for expected in 1..=3 {
        let mut poll = runtime.0.borrow_mut().polls.remove(0);
        assert!(poll(), "the loop keeps polling while the tick continues");
        runtime.0.borrow_mut().polls.insert(0, poll);
        assert_eq!(ticks.get(), expected, "each poll ran one tick");
    }
}

/// The poll that replaces a refused watch ends when the tick returns `false`.
#[test]
fn the_fallback_poll_stops_when_the_tick_stops() {
    let fx = converged_fixture();
    let _server = connect_socket(&fx);
    let wake_fd = fx
        .session
        .wake_fd()
        .map(|fd| fd.try_clone_to_owned().expect("duplicate the wake fd"));
    assert!(wake_fd.is_some());
    let runtime = refusing_runtime("watch refused by the test");
    let ticks = Rc::new(Cell::new(0));
    let tick = {
        let ticks = Rc::clone(&ticks);
        move || {
            ticks.set(ticks.get() + 1);
            ticks.get() < 2
        }
    };

    drive(
        &runtime.handle(),
        wake_fd,
        None,
        tick,
        || None,
        || None,
        &en(),
    );

    let mut poll = runtime.0.borrow_mut().polls.remove(0);
    assert!(poll(), "the first tick continues");
    assert!(!poll(), "the second tick stops the poll");
    assert_eq!(ticks.get(), 2);
}

/// The refusal is reported once, as a localized warning; the loop keeps
/// running instead of failing silently.
#[test]
fn a_refused_descriptor_watch_is_logged_as_a_localized_warning() {
    let fx = converged_fixture();
    let _server = connect_socket(&fx);
    let session = Rc::new(RefCell::new(fx.session));
    let runtime = refusing_runtime(WATCH_RUNTIME_ERROR);

    let logged = captured_warnings(|| {
        drive_session(&runtime, &session);
    });

    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(lines.len(), 1, "exactly one warning: {logged}");
    assert!(lines[0].contains("WARN"), "{logged}");
    let message = en().text(tessera_app::message_ids::DESCRIPTOR_WATCH);
    assert_ne!(message, tessera_app::message_ids::DESCRIPTOR_WATCH.as_str());
    assert!(lines[0].contains(&message), "{logged}");
    assert!(lines[0].contains(WATCH_RUNTIME_ERROR), "{logged}");
}

/// The wake channel's descriptor is watched second, after the backend's. When
/// the runtime refuses that watch, the loop polls and logs a localized warning.
#[test]
fn a_refused_wake_channel_watch_is_logged_as_a_localized_warning() {
    let fx = converged_fixture();
    let _server = connect_socket(&fx);
    let session = Rc::new(RefCell::new(fx.session));
    let (_waker, wakes) = wake_channel().expect("wake channel");
    let wake_fd = session
        .borrow()
        .wake_fd()
        .map(|fd| fd.try_clone_to_owned().expect("duplicate the wake fd"));
    assert!(wake_fd.is_some(), "the backend exposes a wake descriptor");
    let runtime = FakeRuntime::default();
    {
        let mut registrations = runtime.0.borrow_mut();
        registrations.refuse_watch = Some(WAKE_RUNTIME_ERROR.to_owned());
        registrations.accepted_watches = 1;
    }
    let ticks = Rc::new(Cell::new(0));
    let tick = {
        let ticks = Rc::clone(&ticks);
        move || {
            ticks.set(ticks.get() + 1);
            true
        }
    };

    let logged = captured_warnings(|| {
        drive(
            &runtime.handle(),
            wake_fd,
            Some(wakes),
            tick,
            || None,
            || None,
            &pt_br(),
        );
    });

    let lines: Vec<&str> = logged.lines().collect();
    assert_eq!(lines.len(), 1, "exactly one warning: {logged}");
    assert!(lines[0].contains("WARN"), "{logged}");
    let message = pt_br().text(tessera_app::message_ids::WAKE_CHANNEL_WATCH);
    assert_ne!(
        message,
        tessera_app::message_ids::WAKE_CHANNEL_WATCH.as_str()
    );
    assert_ne!(
        message,
        en().text(tessera_app::message_ids::WAKE_CHANNEL_WATCH),
        "an explicit pt-BR localizer wins over the environment's language"
    );
    assert!(lines[0].contains(&message), "{logged}");
    assert!(lines[0].contains(WAKE_RUNTIME_ERROR), "{logged}");
    assert_eq!(runtime.0.borrow().every, [POLL_INTERVAL]);
    assert_eq!(ticks.get(), 0, "registering does not tick");
    let mut poll = runtime.0.borrow_mut().polls.remove(0);
    assert!(poll());
    assert_eq!(ticks.get(), 1, "the fallback poll runs the tick");
}

#[test]
fn a_refused_wake_watch_polls_for_completed_work_before_the_heartbeat() {
    let runtime = FakeRuntime::default();
    {
        let mut registrations = runtime.0.borrow_mut();
        registrations.refuse_watch = Some(WAKE_RUNTIME_ERROR.to_owned());
        registrations.accepted_watches = 1;
    }
    let (backend, _peer) = UnixStream::pair().expect("backend socket");
    let (waker, wakes) = wake_channel().expect("wake channel");
    let (send, receive) = std::sync::mpsc::channel();
    let completed = Rc::new(Cell::new(false));
    let result = Rc::clone(&completed);
    drive(
        &runtime.handle(),
        Some(OwnedFd::from(backend)),
        Some(wakes),
        move || {
            if receive.try_recv().is_ok() {
                result.set(true);
            }
            true
        },
        || None,
        || None,
        &en(),
    );
    runtime.fire_timers();
    std::thread::spawn(move || {
        send.send(()).expect("queue completion");
        waker.wake();
    })
    .join()
    .expect("worker");
    let mut registrations = runtime.0.borrow_mut();
    assert_eq!(
        registrations.every,
        [POLL_INTERVAL],
        "must not wait for heartbeat"
    );
    let mut poll = registrations.polls.remove(0);
    drop(registrations);
    assert!(poll());
    assert!(completed.get(), "the completed work must be consumed");
}

/// The session's deadline is the nearest of the backend's (a debounce), the
/// conciliator's (an outstanding request's settle timeout) and the scheduled
/// return to a workspace.
#[test]
fn the_session_deadline_merges_backend_conciliator_and_workspace_return() {
    // Nothing outstanding: no deadline.
    let mut fx = converged_fixture();
    let clock = fx.manual_clock();
    assert_eq!(fx.session.next_deadline(), None);

    // The backend's own deadline.
    let backend = clock.now() + Duration::from_millis(700);
    *fx.shared.next_deadline.lock().unwrap() = Some(backend);
    assert_eq!(fx.session.next_deadline(), Some(backend));

    // A frame request is out: its answer is due one settle timeout later,
    // before the backend's deadline.
    *fx.shared.apply_frames.lock().unwrap() = false;
    let stuck = rect(20, 20, 600, 600);
    let mut inventory = snapshot();
    inventory.windows.push(window(4, SCREEN_A, stuck));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    let sent_at = clock.now();
    let log = fx.tick();
    assert_eq!(count(&log, "geometry:4:"), 1, "{log:?}");
    assert_eq!(
        fx.session.next_deadline(),
        Some(sent_at + RetryPolicy::default().settle_timeout)
    );
    // An earlier backend deadline wins over the conciliator's.
    let earlier = clock.now() + Duration::from_millis(200);
    *fx.shared.next_deadline.lock().unwrap() = Some(earlier);
    assert_eq!(fx.session.next_deadline(), Some(earlier));

    // A throw schedules the return to the source space one second later.
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: false\n");
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.tick();
    fx.tick();
    let clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ThrowWorkspace(WorkspaceTarget::Right),
    ))
    .map(drop)
    .unwrap();
    let thrown_at = clock.now();
    // The fake window manager carries out the throw, so every order is
    // satisfied and only the return is left.
    let mut inventory = snapshot();
    inventory.windows[0].membership = WorkspaceId::new(1).into();
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.tick();
    fx.tick();
    let backend = clock.now() + Duration::from_millis(1500);
    *fx.shared.next_deadline.lock().unwrap() = Some(backend);
    assert_eq!(
        fx.session.next_deadline(),
        Some(thrown_at + Duration::from_secs(1)),
        "the scheduled return comes before the backend's deadline"
    );
}

/// A tray activation arrives on the tray provider's thread and is queued for
/// the loop. It must wake the loop at once instead of waiting for the
/// heartbeat: with the fixed poll it waited at most 16 ms.
#[test]
fn a_tray_activation_wakes_the_loop_well_before_the_heartbeat() {
    let fx = converged_fixture();
    let _server = connect_socket(&fx);
    let session = Rc::new(RefCell::new(fx.session));
    let (waker, wakes) = wake_channel().expect("wake channel");
    let (actions, requests) = std::sync::mpsc::channel::<TrayAction>();
    let on_action = waking_sender(actions, waker);
    let handled = Rc::new(RefCell::new(Vec::new()));
    let tick = {
        let session = Rc::clone(&session);
        let handled = Rc::clone(&handled);
        // The poller's tick: the backend first, then the queued activations.
        move || {
            session.borrow_mut().handle(Input::Tick).result.unwrap();
            for action in requests.try_iter() {
                handled.borrow_mut().push(action.clone());
                session
                    .borrow_mut()
                    .handle(Input::Tray(action))
                    .result
                    .unwrap();
            }
            true
        }
    };
    let deadline = {
        let session = Rc::clone(&session);
        move || session.borrow().next_deadline()
    };
    let wake_fd = session
        .borrow()
        .wake_fd()
        .map(|fd| fd.try_clone_to_owned().expect("duplicate the wake fd"));
    let runtime = FakeRuntime::default();
    drive(
        &runtime.handle(),
        wake_fd,
        Some(wakes),
        tick,
        deadline,
        || None,
        &en(),
    );
    assert_eq!(
        runtime.0.borrow().readable.len(),
        2,
        "the loop watches the backend's descriptor and the wake channel"
    );
    runtime.fire_timers();
    assert_eq!(
        runtime.scheduled_delay(),
        HEARTBEAT,
        "precondition: idle, the loop sleeps until the heartbeat"
    );

    let bound = HEARTBEAT / 5;
    let sent_at = Instant::now();
    std::thread::spawn(move || on_action(TrayAction::ToggleTiling))
        .join()
        .unwrap();
    assert!(
        runtime.wait_posted(1, bound) > 0,
        "the wake channel never posted to the loop"
    );
    assert!(
        sent_at.elapsed() < bound,
        "the loop woke after {:?}",
        sent_at.elapsed()
    );
    runtime.fire_readable_at(1);
    assert_eq!(*handled.borrow(), [TrayAction::ToggleTiling]);
}

/// The waiter thread posts once per readiness and then waits for the UI callback to
/// drain: a UI callback that is late must not see one post per poll wake-up.
#[test]
fn a_delayed_ui_callback_does_not_flood_the_queue() {
    let runtime = FakeRuntime::default();
    let (backend, mut peer) = UnixStream::pair().expect("backend socket");
    peer.write_all(&[1]).unwrap();
    drive(
        &runtime.handle(),
        Some(OwnedFd::from(backend)),
        None,
        || true,
        || None,
        || None,
        &en(),
    );
    assert_eq!(runtime.wait_posted(0, Duration::from_secs(2)), 1);

    runtime.fire_readable_at(0);
    assert_eq!(
        runtime.wait_total_posts(0, 2, Duration::from_secs(2)),
        2,
        "one post per readiness: the waiter waited for the drain, then re-armed"
    );
}

/// A closed backend socket ends the waiter without spinning on its hang-up.
#[test]
fn a_hung_up_backend_descriptor_ends_the_waiter_without_spinning() {
    let runtime = FakeRuntime::default();
    let (backend, peer) = UnixStream::pair().expect("backend socket");
    drive(
        &runtime.handle(),
        Some(OwnedFd::from(backend)),
        None,
        || true,
        || None,
        || None,
        &en(),
    );
    drop(peer);
    assert!(
        runtime.wait_waiter_exit(0, Duration::from_secs(2)),
        "the waiter kept running on the hang-up"
    );
    assert_eq!(
        runtime.posts(0),
        1,
        "a hang-up posts exactly once so the loop sees it"
    );
}

/// SIGHUP and SIGTERM arrive on the signal thread and are queued for the
/// loop: queuing one wakes the loop too.
#[test]
fn a_signal_wakes_the_loop() {
    let (woke, wakes) = std::sync::mpsc::channel();
    let signals = SignalSource::install_waking(move || {
        let _ = woke.send(());
    })
    .unwrap();
    signal_hook::low_level::raise(signal_hook::consts::SIGHUP).unwrap();

    assert_eq!(
        wakes.recv_timeout(HEARTBEAT / 5),
        Ok(()),
        "the signal thread never woke the loop"
    );
    assert_eq!(
        signals.pending().collect::<Vec<_>>(),
        [SignalIntent::Reload]
    );
}

/// Sets its flag when dropped.
struct DropFlag(Rc<Cell<bool>>);

impl Drop for DropFlag {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

/// A tick that stopped the loop is released at once, and with it what it
/// owns (the daemon's signal source among them), instead of waiting for the
/// watched descriptors to fire again or for the main context to go away.
#[test]
fn a_stopped_loop_releases_its_tick_at_once() {
    let runtime = FakeRuntime::default();
    let (watched, _peer) = UnixStream::pair().expect("socket pair");
    let dropped = Rc::new(Cell::new(false));
    let owned = DropFlag(Rc::clone(&dropped));
    let tick = move || {
        let _keep = &owned;
        false
    };
    drive(
        &runtime.handle(),
        Some(OwnedFd::from(watched)),
        None,
        tick,
        || None,
        || None,
        &en(),
    );
    assert!(!dropped.get(), "the loop holds its tick while running");

    runtime.fire_timers();

    assert!(
        dropped.get(),
        "the tick that returned false must be dropped when the loop stops"
    );
    assert_eq!(
        runtime.0.borrow().readable.len(),
        1,
        "the descriptor watch is still registered, so only the stop released it"
    );
}

/// A backend without a descriptor is not woken by anything: it keeps the
/// fixed poll even when the loop has a wake channel, and the poll drains it.
#[test]
fn a_session_without_a_backend_wake_fd_keeps_the_fixed_poll_with_a_wake_channel() {
    let runtime = FakeRuntime::default();
    let (waker, wakes) = wake_channel().expect("wake channel");
    let ticks = Rc::new(Cell::new(0_u32));
    let counted = Rc::clone(&ticks);

    drive(
        &runtime.handle(),
        None,
        Some(wakes),
        move || {
            counted.set(counted.get() + 1);
            true
        },
        || None,
        || None,
        &en(),
    );

    {
        let registrations = runtime.0.borrow();
        assert_eq!(
            registrations.every,
            [POLL_INTERVAL],
            "fixed poll, not a heartbeat"
        );
        assert!(registrations.timers.is_empty(), "no sleep timer");
        assert!(registrations.readable.is_empty(), "nothing to sleep on");
    }
    waker.wake();
    for expected in 1..=3 {
        let mut poll = runtime.0.borrow_mut().polls.remove(0);
        assert!(poll());
        runtime.0.borrow_mut().polls.insert(0, poll);
        assert_eq!(ticks.get(), expected);
    }
}

/// A re-opened backend has a wake pipe of its own. The loop watches the new
/// one, and the watch of the replaced session ends: its pipe is closed, so it
/// would read as ready for ever.
#[cfg(target_os = "macos")]
#[test]
fn a_reopened_backend_is_watched_on_its_new_descriptor() {
    use tessera_app::runtime::wakeup::{duplicate_wake_fd, follow_backend};
    use tessera_backend::BackendRegistry;
    use tessera_backend_macos::MacOsAxFactory;
    use tessera_backend_macos::client::AxNotification;
    use tessera_backend_macos::mock::MockAxClient;

    static FACTORY: std::sync::LazyLock<MacOsAxFactory<MockAxClient>> =
        std::sync::LazyLock::new(|| {
            let client = MockAxClient::observable();
            client.set_trusted(false);
            MacOsAxFactory::new(Arc::new(client))
        });
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").expect("config");
    let registry = BackendRegistry::new().register(&*FACTORY);
    let (session, _) = App::load_with_registry(path, "en", &registry).expect("session");
    let session = Rc::new(RefCell::new(session));

    let runtime = FakeRuntime::default();
    let ticks = Rc::new(Cell::new(0_u32));
    let tick = {
        let session = Rc::clone(&session);
        let ticks = Rc::clone(&ticks);
        move || {
            ticks.set(ticks.get() + 1);
            session.borrow_mut().handle(Input::Tick).result.unwrap();
            true
        }
    };
    let deadline = {
        let session = Rc::clone(&session);
        move || session.borrow().next_deadline()
    };
    drive(
        &runtime.handle(),
        duplicate_wake_fd(&session.borrow(), &en()),
        None,
        tick,
        deadline,
        follow_backend(Rc::clone(&session), en()),
        &en(),
    );
    assert_eq!(
        runtime.0.borrow().readable.len(),
        1,
        "the loop watches the first session's descriptor"
    );

    // The grant arrives: the tick that notices it re-opens the backend.
    FACTORY.client().set_trusted(true);
    runtime.fire_timers();
    assert_eq!(ticks.get(), 1);
    assert_eq!(
        runtime.0.borrow().readable.len(),
        2,
        "the loop watches the new session's descriptor"
    );

    // The replaced watch ends without a tick.
    runtime.fire_readable_at(0);
    assert_eq!(runtime.0.borrow().readable.len(), 1);
    assert_eq!(ticks.get(), 1, "the replaced session wakes nothing");

    // An event of the new session reaches the loop through its descriptor.
    FACTORY.client().emit(AxNotification::DisplaysReconfigured);
    assert!(
        runtime.wait_posted(0, HEARTBEAT / 5) > 0,
        "the new session's descriptor never woke the loop"
    );
    runtime.fire_readable_at(0);
    assert_eq!(ticks.get(), 2, "the new descriptor wakes the loop");
}

#[test]
fn a_wake_channel_reads_ready_once_woken_and_drains_healthy() {
    let (waker, wakes) = wake_channel().expect("wake channel");
    let reader = wakes
        .reader()
        .expect("duplicate")
        .expect("a descriptor on unix");
    waker.wake();
    assert!(wakes.drain(), "a healthy channel drains without failing");
    drop(reader);
}

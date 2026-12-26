// SPDX-License-Identifier: GPL-3.0-or-later
//! Event producers behind [`AxClient::observe`](super::AxClient::observe).
//!
//! - one `AXObserver` per regular app (window created / destroyed / moved /
//!   resized / title changed / miniaturized / deminiaturized, app focus changed), its
//!   run-loop source installed on a dedicated thread; windows already open at attach
//!   announce themselves as created;
//! - `NSWorkspace` launch and terminate notifications, which ask that thread
//!   to resync the observed apps (a launched app starts being observed, a
//!   terminated one reports its windows destroyed) and are announced, so the inventory is
//!   read at once; hide and unhide ask it to re-read
//!   every window's state; an active Space change resyncs and is announced; an app
//!   activation (Cmd-Tab, a click) announces that app's focused window, which no
//!   `AXFocusedWindowChanged` reports;
//! - `CGDisplayRegisterReconfigurationCallback` for display changes.
//!
//! UNRUN needs a real macOS session with Accessibility (TCC) consent.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2_app_kit::{
    NSEvent, NSEventMask, NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification,
    NSWorkspaceDidActivateApplicationNotification, NSWorkspaceDidHideApplicationNotification,
    NSWorkspaceDidLaunchApplicationNotification, NSWorkspaceDidTerminateApplicationNotification,
    NSWorkspaceDidUnhideApplicationNotification, NSWorkspaceDidWakeNotification,
    NSWorkspaceScreensDidWakeNotification, NSWorkspaceSessionDidBecomeActiveNotification,
    NSWorkspaceSessionDidResignActiveNotification,
};
use objc2_application_services::{AXObserver, AXUIElement};
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopRunResult, CFRunLoopSource, CFRunLoopSourceContext, CFString,
    CFType, Type, kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGDirectDisplayID, CGDisplayChangeSummaryFlags, CGDisplayRegisterReconfigurationCallback,
    CGDisplayRemoveReconfigurationCallback, CGError, CGEvent,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNotificationName, NSObjectProtocol,
};
use tessera_backend::operation::Clock;
use tessera_backend::{Heartbeat, WindowId};

use super::{AxAttribute, Element, check, copy, is_managed, read_string, snapshot};
use crate::client::notification::{APP_NOTIFICATIONS, Kind, WINDOW_NOTIFICATIONS};
use crate::client::{AxNotification, AxObservation, AxSink, AxWindowState};
use crate::error::AxError;
use crate::error::lock;
use crate::registry::{Entry, TrackedWindows};

mod app;
mod attach;
mod monitors;
use app::*;
use attach::*;
use monitors::*;

impl TrackedWindows<Element> {
    fn element_id(&self, el: &AXUIElement) -> Option<WindowId> {
        let wanted: &CFType = el.as_ref();
        self.id_of(|e| {
            let known: &CFType = e.0.as_ref();
            known == wanted
        })
    }

    /// Marks `el` as a seen top-level window and returns its id.
    fn intern_seen(&mut self, pid: u32, app_id: &str, el: &AXUIElement) -> WindowId {
        self.seen(pid, app_id, Element(el.retain()), |a, b| a == b)
    }
}

/// What the observer thread shares with the client and the session.
#[derive(Clone)]
pub(super) struct Shared {
    pub(super) registry: Arc<Mutex<TrackedWindows<Element>>>,
    /// The apps heard from since their last read; see `SystemAxClient::heard`.
    pub(super) heard: Arc<Mutex<HashSet<u32>>>,
    /// The only bundle to observe; see `SystemAxClient::only_app`.
    pub(super) only_app: Option<&'static str>,
    pub(super) sink: AxSink,
}

/// The listed windows not yet subscribed by this observer.
fn untracked<'a, T>(
    listed: &'a [T],
    subscribed: &[T],
    same: impl Fn(&T, &T) -> bool,
) -> Vec<&'a T> {
    listed
        .iter()
        .filter(|window| !subscribed.iter().any(|known| same(window, known)))
        .collect()
}

/// Calls `track` for each registered window not yet subscribed, with the subscription list
/// unlocked: `track` does AX IPC.
fn subscribe_missing<T: Clone>(
    registered: &[T],
    subscribed: &Mutex<Vec<T>>,
    same: impl Fn(&T, &T) -> bool,
    mut track: impl FnMut(&T),
) {
    let fresh: Vec<T> = {
        let subscribed = lock(subscribed);
        untracked(registered, &subscribed, same)
            .into_iter()
            .cloned()
            .collect()
    };
    for window in &fresh {
        track(window);
    }
}

/// Re-reads the state of every tracked window and announces it.
fn announce_states(registry: &Arc<Mutex<TrackedWindows<Element>>>, sink: &AxSink) {
    let entries: Vec<Entry<Element>> = lock(registry).entries().to_vec();
    // The AX reads happen outside the lock: each is an IPC to the app.
    for entry in entries {
        if let Ok(snap) = snapshot(&entry) {
            sink(AxNotification::WindowStateChanged(
                entry.id,
                AxWindowState::from(&snap),
            ));
        }
    }
}

/// Announces the focused window of the frontmost app, as its own `AXFocusedWindowChanged`
/// would; an app that is not observed (not a regular app) has no managed window to announce.
fn announce_frontmost(apps: &HashMap<i32, AppObserver>) {
    let Some(pid) = NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier())
    else {
        return;
    };
    if let Some(app) = apps.get(&pid) {
        // SAFETY: a valid pid; the call has no other preconditions.
        let element = unsafe { AXUIElement::new_application(pid) };
        app.ctx
            .handle(&app.observer, &element, Kind::FocusedWindowChanged.name());
    }
}

/// Ends the wait of the observer thread from any thread.
struct Waker {
    source: CFRetained<CFRunLoopSource>,
    run_loop: OnceLock<CFRetained<CFRunLoop>>,
}

// SAFETY: `CFRunLoopSourceSignal` and `CFRunLoopWakeUp`, the only calls made off the observer
// thread, may be called from any thread; retain counts are atomic.
unsafe impl Send for Waker {}
// SAFETY: as for `Send` above; `OnceLock` guards the one write.
unsafe impl Sync for Waker {}

impl Waker {
    fn new() -> Option<Self> {
        unsafe extern "C-unwind" fn perform(_: *mut c_void) {}
        let mut context = CFRunLoopSourceContext {
            version: 0,
            info: std::ptr::null_mut(),
            retain: None,
            release: None,
            copyDescription: None,
            equal: None,
            hash: None,
            schedule: None,
            cancel: None,
            perform: Some(perform),
        };
        // SAFETY: a version 0 context without `info`, copied by the call.
        let source = unsafe { CFRunLoopSource::new(None, 0, &mut context) }?;
        Some(Self {
            source,
            run_loop: OnceLock::new(),
        })
    }

    /// Makes the calling thread's run loop the one [`wake`](Self::wake) ends the wait of.
    fn install(&self) {
        if let Some(run_loop) = CFRunLoop::current() {
            // SAFETY: reading an immutable CF constant.
            run_loop.add_source(Some(&self.source), unsafe { kCFRunLoopDefaultMode });
            let _ = self.run_loop.set(run_loop);
        }
    }

    /// The signal stays set until the run loop handles it, so a wake before the wait counts.
    fn wake(&self) {
        self.source.signal();
        if let Some(run_loop) = self.run_loop.get() {
            run_loop.wake_up();
        }
    }
}

/// The requests the main thread leaves for the observer thread; each is taken once per pass.
#[derive(Clone)]
struct Wakeups {
    waker: Arc<Waker>,
    resync: Arc<AtomicBool>,
    refresh: Arc<AtomicBool>,
    activated: Arc<AtomicBool>,
    inventory: Arc<AtomicBool>,
}

impl Wakeups {
    fn new(inventory: Arc<AtomicBool>) -> Option<Self> {
        Some(Self {
            waker: Arc::new(Waker::new()?),
            resync: Arc::default(),
            refresh: Arc::default(),
            activated: Arc::default(),
            inventory,
        })
    }

    fn raise(&self, flag: &Arc<AtomicBool>) -> impl Fn() + use<> {
        let (flag, waker) = (flag.clone(), self.waker.clone());
        move || {
            flag.store(true, Ordering::Release);
            waker.wake();
        }
    }
}

fn take(flag: &AtomicBool) -> bool {
    flag.swap(false, Ordering::AcqRel)
}

fn run(
    shared: &Shared,
    stop: &AtomicBool,
    wakeups: &Wakeups,
    clock: &dyn Clock,
    mouse: std::sync::mpsc::Receiver<HitRequest>,
) {
    let mut apps = Apps::new();
    let mut heartbeat = Heartbeat::observer();
    wakeups.waker.install();
    while !stop.load(Ordering::Acquire) {
        // Registry IDs are local counters, unrelated to AppKit window numbers.
        if let Ok(request) = mouse.try_recv() {
            if let Some(note) = request.resolve(|(x, y)| {
                super::window_at_matching(&shared.registry, x, y, super::clickable_window)
            }) {
                (shared.sink)(note);
            }
            // Signals coalesce. Check for another request after servicing the run loop.
            wakeups.waker.wake();
        }
        let requested = take(&wakeups.resync) || apps.retry_due(clock.now());
        if heartbeat.due(requested, clock) {
            apps.sync(shared.only_app, &wakeups.waker, clock);
        }
        apps.attach_answered(shared, clock);
        if take(&wakeups.refresh) {
            announce_states(&shared.registry, &shared.sink);
        }
        if take(&wakeups.activated) {
            announce_frontmost(&apps.attached);
        }
        if take(&wakeups.inventory) {
            for app in apps.attached.values() {
                app.ctx.track_registered(&app.observer);
            }
        }
        // SAFETY: reading an immutable CF constant.
        let mode = unsafe { kCFRunLoopDefaultMode };
        let result = CFRunLoop::run_in_mode(mode, Heartbeat::OBSERVER_SLICE.as_secs_f64(), true);
        if result == CFRunLoopRunResult::Finished {
            std::thread::sleep(Heartbeat::OBSERVER_SLICE);
        }
    }
    for (_, app) in apps.attached.drain() {
        app.detach();
    }
}

unsafe extern "C-unwind" fn on_display_reconfigured(
    _display: CGDirectDisplayID,
    flags: CGDisplayChangeSummaryFlags,
    user_info: *mut c_void,
) {
    // The callback fires once before and once after each reconfiguration.
    if flags.contains(CGDisplayChangeSummaryFlags::BeginConfigurationFlag) {
        return;
    }
    tessera_backend::trace::log_event_detail(
        crate::adapter::MACOS_SLUG,
        &format_args!("display reconfiguration finished flags={}", flags.0),
    );
    // SAFETY: `user_info` is the `AxSink` leaked by `start`, freed only after the
    // callback is removed.
    let sink = unsafe { &*user_info.cast::<AxSink>() };
    sink(AxNotification::DisplaysReconfigured);
}

/// Every producer; dropping it stops them all.
struct Observation {
    stop: Arc<AtomicBool>,
    waker: Arc<Waker>,
    thread: Option<JoinHandle<()>>,
    center: Retained<NSNotificationCenter>,
    tokens: Vec<Retained<ProtocolObject<dyn NSObjectProtocol>>>,
    monitors: Vec<Retained<AnyObject>>,
    display_sink: *mut AxSink,
}

// SAFETY: the raw pointer is only dereferenced by the CoreGraphics callback and freed in
// `Drop` after the callback is removed; the notification center and its observer tokens
// are thread-safe Foundation objects; the join handle is `Send + Sync`.
unsafe impl Send for Observation {}
// SAFETY: as for `Send` above; the pointer and the Foundation objects are never mutated
// through a shared reference.
unsafe impl Sync for Observation {}

impl Drop for Observation {
    fn drop(&mut self) {
        if !self.display_sink.is_null() {
            // SAFETY: same callback and user_info as at registration.
            unsafe {
                CGDisplayRemoveReconfigurationCallback(
                    Some(on_display_reconfigured),
                    self.display_sink.cast(),
                );
                drop(Box::from_raw(self.display_sink));
            }
            self.display_sink = std::ptr::null_mut();
        }
        for token in self.tokens.drain(..) {
            // SAFETY: the token was returned by this center's `addObserverForName`.
            unsafe { self.center.removeObserver(token.as_ref()) };
        }
        for monitor in self.monitors.drain(..) {
            // SAFETY: the monitor was returned by `addGlobalMonitorForEventsMatchingMask`.
            unsafe { NSEvent::removeMonitor(&monitor) };
        }
        self.stop.store(true, Ordering::Release);
        self.waker.wake();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Starts every producer; `None` when the observer thread cannot be spawned.
pub(super) fn start(
    shared: Shared,
    inventory: Arc<AtomicBool>,
    clock: Arc<dyn Clock>,
) -> Option<AxObservation> {
    let stop = Arc::new(AtomicBool::new(false));
    let wakeups = Wakeups::new(inventory)?;
    let watch_mouse = shared.only_app.is_none();
    let sink = shared.sink.clone();
    let (send_mouse, mouse) = mouse_channel(wakeups.waker.clone(), sink.clone());
    let thread = {
        let (stop, wakeups) = (stop.clone(), wakeups.clone());
        std::thread::Builder::new()
            .name("tessera-ax-observer".to_owned())
            .spawn(move || run(&shared, &stop, &wakeups, clock.as_ref(), mouse))
            .ok()?
    };

    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: the names are valid notification names; `None` object and queue mean "any
    // sender, deliver on the posting thread"; the handlers only store an atomic or call the
    // non-blocking sink.
    let tokens = notifications(&wakeups, &sink)
        .iter()
        .map(|(name, block)| unsafe {
            center.addObserverForName_object_queue_usingBlock(Some(name), None, None, block)
        })
        .collect();
    let mut observation = Observation {
        stop,
        waker: wakeups.waker.clone(),
        thread: Some(thread),
        center,
        tokens,
        monitors: if watch_mouse {
            mouse_monitors(send_mouse)
        } else {
            Vec::new()
        },
        display_sink: std::ptr::null_mut(),
    };

    let display_sink = Box::into_raw(Box::new(sink));
    // SAFETY: the callback matches the expected signature; `display_sink` stays valid
    // until `Drop` removes the callback.
    let code = unsafe {
        CGDisplayRegisterReconfigurationCallback(Some(on_display_reconfigured), display_sink.cast())
    };
    if code != CGError::Success {
        // SAFETY: `display_sink` was allocated with `Box::into_raw` above.
        unsafe { drop(Box::from_raw(display_sink)) };
        return None;
    }
    observation.display_sink = display_sink;
    Some(Box::new(observation))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registered_window_is_subscribed_once_and_a_failure_stays_eligible() {
        let subscribed = Mutex::new(vec![1]);
        let mut attempts = Vec::new();
        let healthy = std::cell::Cell::new(false);
        let mut read = |registered: &[i32]| {
            subscribe_missing(
                registered,
                &subscribed,
                |a, b| a == b,
                |window| {
                    assert!(subscribed.try_lock().is_ok(), "no guard held during AX IPC");
                    attempts.push(*window);
                    if healthy.get() {
                        subscribed.lock().unwrap().push(*window);
                    }
                },
            );
        };
        read(&[1, 2]);
        healthy.set(true);
        read(&[1, 2]);
        read(&[1, 2]);
        assert_eq!(attempts, [2, 2]);
        assert_eq!(*subscribed.lock().unwrap(), [1, 2]);
    }
    #[test]
    fn attach_announces_each_registered_window_once() {
        let subscribed = Mutex::new(Vec::new());
        let mut announced = Vec::new();
        let mut attach = |registered: &[WindowId]| {
            subscribe_missing(
                registered,
                &subscribed,
                |a, b| a == b,
                |window| {
                    assert!(subscribed.try_lock().is_ok(), "no guard held during AX IPC");
                    subscribed.lock().unwrap().push(*window);
                    announced.push(AxNotification::WindowCreated(*window));
                },
            );
        };
        let registered = [WindowId::new(7), WindowId::new(8)];
        attach(&registered);
        attach(&registered);
        assert_eq!(
            announced,
            [
                AxNotification::WindowCreated(WindowId::new(7)),
                AxNotification::WindowCreated(WindowId::new(8))
            ]
        );
        assert_eq!(*subscribed.lock().unwrap(), registered);
    }
    #[test]
    fn a_started_and_an_ended_app_are_announced_and_wake_the_observer() {
        let wakeups = Wakeups::new(Arc::default()).expect("a run loop source");
        let seen: Arc<Mutex<Vec<AxNotification>>> = Arc::default();
        let sink: AxSink = Arc::new({
            let seen = seen.clone();
            move |notification| lock(&seen).push(notification)
        });
        // SAFETY: reading immutable `NSWorkspace` notification-name statics.
        let names = unsafe {
            [
                NSWorkspaceDidLaunchApplicationNotification,
                NSWorkspaceDidTerminateApplicationNotification,
            ]
        };
        let handlers = notifications(&wakeups, &sink);
        for name in names {
            let (_, handler) = handlers
                .iter()
                .find(|(known, _)| *known == name)
                .expect("observed");
            // SAFETY: a valid name and no sender.
            let posted = unsafe { NSNotification::notificationWithName_object(name, None) };
            handler.call((NonNull::from(&*posted),));
            assert!(take(&wakeups.resync), "the observer resyncs its apps");
        }
        assert_eq!(*lock(&seen), [AxNotification::ApplicationsChanged; 2]);
    }

    #[test]
    fn a_wake_ends_the_wait_of_the_run_loop_also_when_it_comes_first() {
        use std::time::{Duration, Instant};

        const WAIT: Duration = Duration::from_secs(20);
        let waker = Arc::new(Waker::new().expect("a run loop source"));
        waker.wake();
        let (ready, installed) = std::sync::mpsc::channel();
        let thread = std::thread::spawn({
            let waker = waker.clone();
            move || {
                let wait = || {
                    // SAFETY: reading an immutable CF constant.
                    let mode = unsafe { kCFRunLoopDefaultMode };
                    CFRunLoop::run_in_mode(mode, WAIT.as_secs_f64(), true)
                };
                waker.install();
                let first = wait();
                ready.send(()).expect("the test waits");
                (first, wait())
            }
        });
        let start = Instant::now();
        installed.recv().expect("the first wait ended");
        waker.wake();
        let ended = thread.join().expect("the waiting thread");
        assert_eq!(
            ended,
            (
                CFRunLoopRunResult::HandledSource,
                CFRunLoopRunResult::HandledSource
            )
        );
        assert!(start.elapsed() < WAIT);
    }

    #[test]
    fn observer_heartbeat_follows_injected_clock() {
        use std::time::Duration;
        use tessera_backend_test_support::FakeClock;

        let clock = FakeClock::new();
        let mut heartbeat = Heartbeat::observer();
        assert!(heartbeat.due(false, &clock));
        clock.advance(Heartbeat::RESYNC_PERIOD - Duration::from_millis(1));
        assert!(!heartbeat.due(false, &clock));
        clock.advance(Duration::from_millis(1));
        assert!(heartbeat.due(false, &clock));
    }
}

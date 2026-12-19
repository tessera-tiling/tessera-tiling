// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;
use tessera_ui::WakeRegistration;
use tessera_ui_platform_windows::runtime::*;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{PostQuitMessage, PostThreadMessageW, WM_QUIT};

/// Cuts a stuck message loop short from a plain thread. A window timer cannot do
/// this: `DestroyWindow` (what `DefWindowProc` does with an unhandled `WM_CLOSE`)
/// kills the window's timers, so the test would hang instead of failing.
struct Guard {
    done: Sender<()>,
    thread: JoinHandle<()>,
    fired: Arc<AtomicBool>,
}

impl Guard {
    /// Posts `WM_QUIT` to the calling thread after 5 s unless [`Self::fired`] came first.
    fn arm() -> Self {
        let (done, disarmed) = channel::<()>();
        let fired = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&fired);
        // SAFETY: `GetCurrentThreadId` has no preconditions.
        let test_thread = unsafe { GetCurrentThreadId() };
        let thread = std::thread::spawn(move || {
            // Only a timeout fires it: a disconnect means the test finished in time.
            let waited = disarmed.recv_timeout(Duration::from_secs(5));
            if waited == Err(RecvTimeoutError::Timeout) {
                flag.store(true, Ordering::SeqCst);
                // SAFETY: posts a plain message to the test thread, which owns a queue.
                let _ = unsafe { PostThreadMessageW(test_thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
            }
        });
        Self {
            done,
            thread,
            fired,
        }
    }

    /// Disarms the guard (so it cannot hit a later test on a reused thread id) and says
    /// whether it had to cut the loop short.
    fn fired(self) -> bool {
        drop(self.done);
        self.thread.join().expect("guard thread");
        self.fired.load(Ordering::SeqCst)
    }
}

/// A trigger from another thread, before the loop runs, reaches the callback on
/// the UI thread only when the loop pumps; one after unregistering does nothing.
#[test]
fn a_wake_trigger_runs_on_the_ui_thread_and_after_unregister_does_nothing() {
    let runtime = Runtime::default();
    let ui_thread = std::thread::current().id();
    let calls = Rc::new(Cell::new(0_u32));
    let seen = Rc::clone(&calls);
    let (registration, trigger) = runtime
        .register_wake(Box::new(move || {
            assert_eq!(std::thread::current().id(), ui_thread);
            seen.set(seen.get() + 1);
            // SAFETY: posts `WM_QUIT` to the calling (UI) thread's queue.
            unsafe { PostQuitMessage(0) };
            true
        }))
        .expect("a wake source registers");
    let posted = trigger.clone();
    std::thread::spawn(move || posted.trigger())
        .join()
        .expect("posting does not panic off the UI thread");
    assert_eq!(calls.get(), 0, "posting never runs the callback inline");
    let guard = Guard::arm();
    runtime.run();
    assert!(!guard.fired(), "the wake never reached the loop");
    assert_eq!(calls.get(), 1);

    drop(registration);
    trigger.trigger();
    let guard = Guard::arm();
    // SAFETY: posts `WM_QUIT` to this thread so the pump ends after the stale post.
    unsafe { PostQuitMessage(0) };
    runtime.run();
    let _ = guard.fired();
    assert_eq!(calls.get(), 1, "a trigger after unregistering is a no-op");
    drop(runtime);
    trigger.trigger();
}

/// A post already queued when the registration drops must not reach the callback.
#[test]
fn a_queued_wake_after_unregister_never_runs() {
    let runtime = Runtime::default();
    let calls = Rc::new(Cell::new(0_u32));
    let seen = Rc::clone(&calls);
    let (registration, trigger) = runtime
        .register_wake(Box::new(move || {
            seen.set(seen.get() + 1);
            true
        }))
        .expect("a wake source registers");
    trigger.trigger();
    drop(registration);
    let guard = Guard::arm();
    // SAFETY: posts `WM_QUIT` to this thread so the pump ends after the queued post.
    unsafe { PostQuitMessage(0) };
    runtime.run();
    let _ = guard.fired();
    assert_eq!(calls.get(), 0, "an unregistered wake ran");
}

/// A callback that drops its own registration is not reinserted, so a second
/// queued post finds nothing.
#[test]
fn a_callback_that_drops_its_registration_is_not_reinserted() {
    let runtime = Runtime::default();
    let calls = Rc::new(Cell::new(0_u32));
    let seen = Rc::clone(&calls);
    let slot: Rc<RefCell<Option<WakeRegistration>>> = Rc::default();
    let own = Rc::clone(&slot);
    let (registration, trigger) = runtime
        .register_wake(Box::new(move || {
            seen.set(seen.get() + 1);
            own.borrow_mut().take();
            true
        }))
        .expect("a wake source registers");
    *slot.borrow_mut() = Some(registration);
    trigger.trigger();
    trigger.trigger();
    let guard = Guard::arm();
    // SAFETY: posts `WM_QUIT` to this thread so the pump ends after the queued posts.
    unsafe { PostQuitMessage(0) };
    runtime.run();
    let _ = guard.fired();
    assert_eq!(calls.get(), 1, "the dropped registration was reinserted");
}

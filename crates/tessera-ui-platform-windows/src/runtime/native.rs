// SPDX-License-Identifier: GPL-3.0-or-later
//! Message-loop runtime: `every` and `once_after` over `SetTimer`, and `register_wake`
//! over `PostMessageW`, on a hidden window of the UI thread.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, KillTimer, PostMessageW, PostQuitMessage, SPI_SETHIGHCONTRAST,
    SetTimer, WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_ENDSESSION, WM_QUERYENDSESSION,
    WM_SETTINGCHANGE, WM_SYSCOLORCHANGE, WM_TIMER, WS_OVERLAPPED,
};
use windows::core::w;

use crate::clipboard;
use crate::error::{NativeFailure, Win32NativeError};
use crate::guard::{guarded, guarded_winui};
use crate::util::timer_millis;
use crate::window;
use tessera_ui::toolkit::names::UNPLACED;
use tessera_ui::{WakeRegistration, WakeTrigger};

enum Timer {
    Once(Box<dyn FnOnce()>),
    Every(Box<dyn FnMut() -> bool>),
}

/// Posted to the runtime window; `wparam` is the registration id.
const WM_WAKE: u32 = WM_APP + 1;

/// Registration ids are unique per process, so a message posted to a reused window
/// handle never matches another runtime's registration.
static NEXT_WAKE: AtomicUsize = AtomicUsize::new(1);

struct Wake {
    callback: Box<dyn FnMut() -> bool>,
    cancelled: Rc<Cell<bool>>,
}

type Wakes = Rc<RefCell<HashMap<usize, Wake>>>;

struct State {
    hwnd: Cell<HWND>,
    next_id: Cell<usize>,
    timers: RefCell<HashMap<usize, Timer>>,
    wakes: Wakes,
}

/// Timers and the message loop of the UI thread.
pub struct Runtime {
    // Boxed so the pointer handed to the window stays valid when `Runtime` moves.
    state: Box<State>,
}

impl Default for Runtime {
    fn default() -> Self {
        Self {
            state: Box::new(State {
                hwnd: Cell::new(HWND::default()),
                next_id: Cell::new(1),
                timers: RefCell::new(HashMap::new()),
                wakes: Wakes::default(),
            }),
        }
    }
}

impl Runtime {
    pub fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        self.schedule(interval, Timer::Every(callback));
    }

    pub fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        self.schedule(delay, Timer::Once(callback));
    }

    /// Runs `callback` on the UI thread each time the returned trigger posts to the
    /// runtime window. The window is created now so a trigger never races its creation.
    pub fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), tessera_ui::UiRuntimeError> {
        let hwnd = self.ensure_window().ok_or_else(|| {
            tessera_ui::UiRuntimeError::catalog(NativeFailure::NoRuntimeWindow.message_id())
        })?;
        let id = NEXT_WAKE.fetch_add(1, Ordering::Relaxed);
        let cancelled = Rc::new(Cell::new(false));
        self.state.wakes.borrow_mut().insert(
            id,
            Wake {
                callback,
                cancelled: Rc::clone(&cancelled),
            },
        );
        let raw = hwnd.0 as isize;
        let wakes = Rc::clone(&self.state.wakes);
        Ok(WakeRegistration::new(
            move || {
                // SAFETY: posting to a stale handle only fails, and failing is the no-op.
                let _ = unsafe {
                    PostMessageW(
                        Some(HWND(raw as *mut std::ffi::c_void)),
                        WM_WAKE,
                        WPARAM(id),
                        LPARAM(0),
                    )
                };
            },
            move || {
                // From inside its own callback the entry is out of the map: flag it so
                // `on_wake` does not put it back.
                cancelled.set(true);
                wakes.borrow_mut().remove(&id);
            },
        ))
    }

    /// Pumps messages (timers, HUD, preferences window) until [`Self::quit`].
    pub fn run(&self) {
        window::pump();
    }

    /// Ends [`Self::run`]. Must be called on the UI thread.
    pub fn quit(&self) {
        // SAFETY: posts `WM_QUIT` to the calling thread's queue.
        unsafe { PostQuitMessage(0) };
    }

    fn schedule(&self, after: Duration, timer: Timer) {
        let Some(hwnd) = self.ensure_window() else {
            return;
        };
        let id = self.state.next_id.get();
        self.state.next_id.set(id + 1);
        // SAFETY: `hwnd` is the live hidden window of this thread.
        let armed = unsafe { SetTimer(Some(hwnd), id, timer_millis(after), None) };
        if armed != 0 {
            self.state.timers.borrow_mut().insert(id, timer);
        }
    }

    /// Puts `text` on the clipboard, owned by the runtime window.
    pub fn copy_text(&self, text: &str) -> Result<(), Win32NativeError> {
        self.ensure_window()
            .ok_or_else(|| Win32NativeError::from(NativeFailure::RuntimeWindowCreate))
            .and_then(|owner| clipboard::copy_text(owner, text))
    }

    /// The hidden window of the runtime, created on first use: the owner of
    /// what this process puts on the clipboard.
    pub(crate) fn ensure_window(&self) -> Option<HWND> {
        let current = self.state.hwnd.get();
        if !current.is_invalid() {
            return Some(current);
        }
        static CLASS: std::sync::Once = std::sync::Once::new();
        CLASS.call_once(|| window::register_class(w!("TesseraRuntime"), Some(proc)));
        // SAFETY: `state` is boxed and outlives the window (destroyed in `Drop`).
        let hwnd = unsafe {
            window::create(
                WINDOW_EX_STYLE(0),
                w!("TesseraRuntime"),
                "",
                WS_OVERLAPPED,
                window::Geometry {
                    x: UNPLACED,
                    y: UNPLACED,
                    width: UNPLACED,
                    height: UNPLACED,
                },
                None,
                &raw const *self.state,
            )
        }
        .ok()?;
        self.state.hwnd.set(hwnd);
        Some(hwnd)
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let hwnd = self.state.hwnd.get();
        if !hwnd.is_invalid() {
            // SAFETY: the window belongs to this thread; destroying it stops
            // any further `WM_TIMER` reaching the soon-freed state.
            let _ = unsafe { DestroyWindow(hwnd) };
        }
    }
}

impl State {
    fn on_timer(&self, hwnd: HWND, id: usize) {
        // Taken out of the map first: the callback may schedule more timers.
        let timer = self.timers.borrow_mut().remove(&id);
        match timer {
            Some(Timer::Once(callback)) => {
                kill(hwnd, id);
                guarded_winui("winui timer", (), callback);
            }
            Some(Timer::Every(mut callback)) => {
                if guarded_winui("winui timer", false, &mut callback) {
                    self.timers.borrow_mut().insert(id, Timer::Every(callback));
                } else {
                    kill(hwnd, id);
                }
            }
            None => kill(hwnd, id),
        }
    }

    fn on_wake(&self, id: usize) {
        // Taken out first: the callback may register or drop wake sources.
        let wake = self.wakes.borrow_mut().remove(&id);
        if let Some(mut wake) = wake
            && guarded_winui("winui wake", false, &mut wake.callback)
            && !wake.cancelled.get()
        {
            self.wakes.borrow_mut().insert(id, wake);
        }
    }
}

fn kill(hwnd: HWND, id: usize) {
    // SAFETY: `hwnd` owns timer `id`; killing an absent timer only errors.
    let _ = unsafe { KillTimer(Some(hwnd), id) };
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: forwards the arguments of this very call.
    guarded("timer window procedure", LRESULT(0), || unsafe {
        proc_inner(hwnd, msg, wparam, lparam)
    })
}

unsafe fn proc_inner(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: only windows created with a `State` in `ensure_window` use this class.
    if let Some(state) = unsafe { window::state::<State>(hwnd, msg, lparam) } {
        if msg == WM_TIMER {
            state.on_timer(hwnd, wparam.0);
            return LRESULT(0);
        }
        if msg == WM_WAKE {
            state.on_wake(wparam.0);
            return LRESULT(0);
        }
    }
    match msg {
        // The WinRT event for a contrast theme needs a `CoreWindow`, which this process has not.
        WM_SYSCOLORCHANGE => crate::appearance::system_colors_changed(),
        WM_SETTINGCHANGE if wparam.0 == SPI_SETHIGHCONTRAST.0 as usize => {
            crate::appearance::system_colors_changed();
        }
        WM_CLOSE => {
            // An external close (`taskkill` without /F, Restart Manager) would otherwise reach
            // `DefWindowProc`, destroy this window and leave a live process without timers:
            // end `run` so the normal shutdown runs.
            // SAFETY: posts `WM_QUIT` to the calling thread's queue.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        // Logoff, restart and shutdown must never be vetoed: there is nothing to save.
        WM_QUERYENDSESSION => return LRESULT(1),
        WM_ENDSESSION => {
            // The session is really ending (FALSE means it was cancelled): end `run` so the
            // tray and the MCP socket are released before the OS stops waiting for us.
            if wparam.0 != 0 {
                // SAFETY: posts `WM_QUIT` to the calling thread's queue.
                unsafe { PostQuitMessage(0) };
            }
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: forwards the window's own message unchanged.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
    use std::thread::JoinHandle;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        IsWindow, MSG, PM_NOREMOVE, PeekMessageW, PostMessageW, PostThreadMessageW, SendMessageW,
        WM_QUIT,
    };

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
                    let _ =
                        unsafe { PostThreadMessageW(test_thread, WM_QUIT, WPARAM(0), LPARAM(0)) };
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

    /// Windows tells each top-level window that its colours changed; nothing else announces a
    /// contrast theme to a process whose windows have no `CoreWindow`.
    #[test]
    fn a_change_of_the_system_colours_reaches_who_follows_the_appearance() {
        use tessera_ui::system_appearance::SystemAppearanceSource as _;
        use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, PM_REMOVE};
        let runtime = Runtime::default();
        let (source, _registration) =
            crate::WindowsSystemAppearance::new(|callback| runtime.register_wake(callback))
                .expect("the wake of the appearance");
        let heard = Rc::new(Cell::new(0));
        let count = Rc::clone(&heard);
        source.watch(Rc::new(move || count.set(count.get() + 1)));
        let hwnd = runtime.ensure_window().expect("runtime window");
        let told = |message, wparam: usize| {
            let before = heard.get();
            // SAFETY: `hwnd` is the live hidden window of this thread, and `message` is a valid
            // out-pointer.
            unsafe {
                SendMessageW(hwnd, message, Some(WPARAM(wparam)), Some(LPARAM(0)));
                let mut wake = MSG::default();
                while PeekMessageW(&raw mut wake, Some(hwnd), WM_WAKE, WM_WAKE, PM_REMOVE).as_bool()
                {
                    DispatchMessageW(&raw const wake);
                }
            }
            heard.get() - before
        };
        assert_eq!(told(WM_SYSCOLORCHANGE, 0), 1);
        assert_eq!(told(WM_SETTINGCHANGE, SPI_SETHIGHCONTRAST.0 as usize), 1);
        assert_eq!(
            told(WM_SETTINGCHANGE, 0),
            0,
            "another setting repaints nothing"
        );
    }

    /// An external close must end the message loop and leave the window to its owner,
    /// not destroy it and leave `run` blocked forever.
    #[test]
    fn an_external_close_ends_the_loop_and_spares_the_window() {
        let runtime = Runtime::default();
        let hwnd = runtime.ensure_window().expect("runtime window");
        let guard = Guard::arm();
        // SAFETY: `hwnd` is the live hidden window `ensure_window` created on this thread.
        unsafe { PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) }
            .expect("posting WM_CLOSE");

        runtime.run();

        assert!(!guard.fired(), "WM_CLOSE did not end the message loop");
        // SAFETY: `IsWindow` accepts any handle value.
        let alive = unsafe { IsWindow(Some(hwnd)) }.as_bool();
        assert!(alive, "WM_CLOSE destroyed the window");
    }

    /// Logoff and shutdown are never vetoed, a cancelled one changes nothing, and a real
    /// one ends the loop so the normal teardown runs, leaving the window to its owner.
    #[test]
    fn a_session_end_ends_the_loop_without_vetoing_it() {
        let runtime = Runtime::default();
        let hwnd = runtime.ensure_window().expect("runtime window");
        let guard = Guard::arm();

        // SAFETY: `hwnd` is the live hidden window of this thread; the window procedure
        // runs synchronously on it.
        let query =
            unsafe { SendMessageW(hwnd, WM_QUERYENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) };
        assert_eq!(query.0, 1, "WM_QUERYENDSESSION vetoed the session end");

        // SAFETY: as above.
        unsafe { SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(0)), Some(LPARAM(0))) };
        let mut message = MSG::default();
        // SAFETY: `message` is a live, writable MSG; `PM_NOREMOVE` leaves the queue alone.
        let quitting =
            unsafe { PeekMessageW(&raw mut message, None, WM_QUIT, WM_QUIT, PM_NOREMOVE) };
        assert!(!quitting.as_bool(), "a cancelled session end quit the loop");

        // SAFETY: as above.
        unsafe { SendMessageW(hwnd, WM_ENDSESSION, Some(WPARAM(1)), Some(LPARAM(0))) };
        runtime.run();

        assert!(!guard.fired(), "WM_ENDSESSION did not end the message loop");
        // SAFETY: `IsWindow` accepts any handle value.
        let alive = unsafe { IsWindow(Some(hwnd)) }.as_bool();
        assert!(alive, "WM_ENDSESSION destroyed the window");
    }
}

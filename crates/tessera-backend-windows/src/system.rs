// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `Win32Client`: User32, DWM and `IVirtualDesktopManager` (documented API only).
//!
//! Every `unsafe` block sits in a small private function with a `// SAFETY:` comment; the public
//! surface (`SystemWin32Client`) is safe. One dedicated thread owns what Win32 binds to a thread:
//! the `SetWinEventHook` hooks (out-of-context, delivered through its message loop), the
//! `RegisterHotKey` registrations (`WM_HOTKEY` goes to the registering thread), the hidden window
//! that receives `WM_DISPLAYCHANGE`/`WM_DPICHANGED`/`WM_SETTINGCHANGE`, the STA COM apartment of the desktop
//! manager, and the `WH_MOUSE_LL`/`WH_KEYBOARD_LL` hooks of a pick by click (a low-level hook runs
//! on the thread that installed it and needs its message loop). Other calls are thread-safe and
//! run on the caller's thread.
//!
//! Nothing here is exercised off Windows: `cargo check --target x86_64-pc-windows-msvc` only
//! proves it compiles; a real Windows 11 run is still owed.
#![allow(unsafe_code)]

mod conv;
mod monitors;
mod pick_hooks;
mod probe;
mod pump_thread;

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use tessera_backend::operation::Clock;
use tessera_core::observed::{Observed, Unobserved};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
use windows::Win32::UI::WindowsAndMessaging::{
    PostThreadMessageW, SHOW_WINDOW_CMD, ShowWindow, WM_APP, WM_QUIT,
};

use crate::error::Win32CallError;
use crate::events::EventSink;
use crate::types::{DesktopGuid, Hwnd, ShowState, Win32WindowRecord};

use conv::*;
use monitors::*;
use pump_thread::*;

/// The visible Windows session version, from `RtlGetVersion` (unlike `GetVersionEx`, it is not
/// shimmed by the manifest); `None` when the call fails.
pub fn native_session_facts() -> Option<tessera_backend::NativeSessionFacts> {
    use windows::Wdk::System::SystemServices::RtlGetVersion;
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid out-pointer with its size field set.
    unsafe { RtlGetVersion(&mut info) }.ok().ok()?;
    Some(tessera_backend::NativeSessionFacts::Windows {
        major: if info.dwBuildNumber >= 22_000 { 11 } else { 10 },
    })
}

/// The full path of the image `pid` runs (`QueryFullProcessImageNameW`); `None` when the
/// process is gone or refuses a limited query, as a protected or higher-integrity one does.
pub(crate) fn executable_path(pid: u32) -> Option<String> {
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;
    // SAFETY: `OpenProcess` takes plain values; the returned handle is owned by the guard.
    let process = conv::OwnedHandle::new(
        unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?,
    );
    let mut buffer = [0u16; 32_768];
    let mut length = buffer.len() as u32;
    // SAFETY: `buffer` is writable for `length` units, which the call updates to the count written.
    unsafe {
        QueryFullProcessImageNameW(
            process.handle(),
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut length,
        )
    }
    .ok()?;
    Some(String::from_utf16_lossy(&buffer[..length as usize]))
}

/// Resolves the user-facing name embedded in the executable image of process `pid`.
pub(crate) fn executable_display_name(pid: u32) -> Option<String> {
    let path = executable_path(pid)?;
    crate::session::version_resource::name(&path)
}

// ----------------------------------------------------------------- the client

/// Win32 client over the live system. Cheap to share: every method takes `&self`.
pub struct SystemWin32Client {
    sink: Arc<EventSink>,
    jobs: Sender<Job>,
    pump_thread_id: u32,
    pump: Mutex<Option<JoinHandle<()>>>,
    clock: Arc<dyn Clock>,
}

impl SystemWin32Client {
    /// Starts the hook thread and checks DPI awareness.
    ///
    /// # Errors
    /// Returns the Win32 failure when per-monitor DPI awareness, the COM desktop manager, the
    /// event hooks or the display window cannot be had; the adapter is then unavailable.
    pub fn new(clock: Arc<dyn Clock>) -> Result<Self, Win32CallError> {
        require_per_monitor_dpi()?;
        let sink = Arc::new(EventSink::default());
        let (jobs, job_rx) = mpsc::channel::<Job>();
        let (announce, await_side) = crate::pump::handshake::<u32, Win32CallError>();
        let thread_sink = Arc::clone(&sink);
        let handle = std::thread::Builder::new()
            .name("tessera-win32-events".into())
            .spawn(move || pump_thread(thread_sink, job_rx, announce))
            .map_err(|e| Win32CallError::from_code(0, format!("cannot start event thread: {e}")))?;
        let pump_thread_id = match await_side.wait(tessera_backend::timing::BACKEND_CALL_TIMEOUT) {
            Some(Ok(id)) => id,
            Some(Err(error)) => {
                let _ = handle.join();
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::WINDOWS_SLUG,
                    &format_args!("the hook thread failed to start: {error}"),
                );
                return Err(error);
            }
            None => {
                tessera_backend::trace::log_lost_integration(
                    crate::adapter::WINDOWS_SLUG,
                    &"the hook thread did not start in time",
                );
                return Err(Win32CallError::from_code(0, "event thread did not start"));
            }
        };
        Ok(Self {
            sink,
            jobs,
            pump_thread_id,
            pump: Mutex::new(Some(handle)),
            clock,
        })
    }

    /// Runs `work` on the hook thread and waits for its answer.
    fn on_pump<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut PumpState) -> Result<T, Win32CallError> + Send + 'static,
    ) -> Result<T, Win32CallError> {
        crate::pump::run_on_pump(
            &self.jobs,
            || {
                // SAFETY: posts a plain message to a thread id this client started and still owns.
                unsafe { PostThreadMessageW(self.pump_thread_id, WM_APP, WPARAM(0), LPARAM(0)) }
                    .map_err(|e| fail_without_window(&e))
            },
            tessera_backend::timing::BACKEND_CALL_TIMEOUT,
            work,
        )
    }

    fn target_is_elevated(hwnd: HWND) -> bool {
        process_is_elevated(process_id_of(hwnd))
    }

    /// `ShowWindow` returns the previous visibility, never success; a refused UIPI call is only
    /// visible as an unchanged state, so the state is reread here and a target that outranks us
    /// is reported as a refusal.
    fn show(
        &self,
        hwnd: Hwnd,
        command: SHOW_WINDOW_CMD,
        want: ShowState,
    ) -> Result<(), Win32CallError> {
        let raw = to_hwnd(hwnd);
        if !window_exists(raw) {
            return Err(Win32CallError::WindowGone(hwnd));
        }
        // SAFETY: `ShowWindow` accepts any handle value; the result is the previous state.
        let _ = unsafe { ShowWindow(raw, command) };
        if show_state_of(raw) != want && Self::target_is_elevated(raw) {
            return Err(Win32CallError::AccessDenied);
        }
        Ok(())
    }

    /// The desktop of each window, in one round trip; a window the manager cannot place has none,
    /// and a window whose read failed has an unread one.
    fn desktop_ids(
        &self,
        windows: &[HWND],
    ) -> Result<Vec<Observed<Option<DesktopGuid>>>, Win32CallError> {
        let ids: Vec<Hwnd> = windows.iter().copied().map(from_hwnd).collect();
        self.on_pump(move |state| {
            Ok(ids
                .iter()
                // SAFETY: `GetWindowDesktopId` takes a handle value and returns a GUID.
                .map(|&id| unsafe { state.desktops.GetWindowDesktopId(to_hwnd(id)) })
                .map(|guid| {
                    guid.map_or(Observed::Unknown(Unobserved::Unread), |guid| {
                        Observed::Known(desktop_guid(guid))
                    })
                })
                .collect::<Vec<_>>())
        })
    }

    fn record(raw: HWND, desktop: Observed<Option<DesktopGuid>>) -> Option<Win32WindowRecord> {
        let window_rect = raw_rect(window_rect_of(raw).ok()?);
        let pid = process_id_of(raw);
        let state = show_state_of(raw);
        // SAFETY: `MonitorFromWindow` accepts any handle value.
        let monitor = unsafe { MonitorFromWindow(raw, MONITOR_DEFAULTTONEAREST) };
        Some(Win32WindowRecord {
            hwnd: from_hwnd(raw),
            title: window_text(raw),
            class_name: class_name(raw),
            process_id: pid,
            is_visible: window_is_visible(raw),
            is_minimized: state == ShowState::Minimized,
            is_maximized: state == ShowState::Maximized,
            window_rect,
            // Without DWM bounds the window has no invisible border to compensate.
            extended_frame_bounds: frame_bounds_of(raw).map_or(window_rect, raw_rect),
            desktop_id: desktop,
            monitor_id: monitor.0 as usize as u64,
        })
    }
}

impl Drop for SystemWin32Client {
    fn drop(&mut self) {
        // SAFETY: posts `WM_QUIT` to the thread this client started; a failure means it is gone.
        let _ = unsafe { PostThreadMessageW(self.pump_thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(handle) = self.pump.lock().ok().and_then(|mut slot| slot.take()) {
            let _ = handle.join();
        }
    }
}

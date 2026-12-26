// SPDX-License-Identifier: GPL-3.0-or-later
//! The hook thread: its resources, setup and message loop.
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use windows::Win32::Foundation::{ERROR_CLASS_ALREADY_EXISTS, GetLastError, HINSTANCE, HWND};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::Input::KeyboardAndMouse::UnregisterHotKey;
use windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreateWindowExW, DestroyWindow, DispatchMessageW,
    EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE,
    EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND,
    EVENT_SYSTEM_MOVESIZESTART, GetMessageW, MSG, MSGFLT_ALLOW, PM_NOREMOVE, PeekMessageW,
    RegisterClassW, RegisterWindowMessageW, TranslateMessage, UnregisterClassW, WINDOW_EX_STYLE,
    WINDOW_STYLE, WINEVENT_OUTOFCONTEXT, WM_APP, WM_HOTKEY, WM_USER, WNDCLASSW,
};
use windows::core::{PCWSTR, w};

use super::conv::*;
use super::pick_hooks::*;
use crate::error::Win32CallError;
use crate::events::EventSink;
use crate::types::WinEvent;

/// Work that must run on the hook thread (COM apartment, hotkey registration).
pub(super) type Job = crate::pump::PumpJob<PumpState>;

/// What the hook thread owns besides its hooks.
pub(super) struct PumpState {
    pub(super) desktops: IVirtualDesktopManager,
    pub(super) hotkeys: Vec<i32>,
}

/// The hook thread's resources, released in `Drop` on the thread that created them.
pub(super) struct PumpResources {
    hooks: Vec<HWINEVENTHOOK>,
    window: HWND,
    class: PCWSTR,
    class_registered: bool,
    instance: HINSTANCE,
    com: bool,
}

impl Drop for PumpResources {
    fn drop(&mut self) {
        release_pick_hooks();
        for hook in self.hooks.drain(..) {
            // SAFETY: each hook was returned by `SetWinEventHook` on this thread and is released once.
            let _ = unsafe { UnhookWinEvent(hook) };
        }
        if !self.window.is_invalid() {
            // SAFETY: the window was created on this thread; the class was registered by it.
            let _ = unsafe { DestroyWindow(self.window) };
        }
        if self.class_registered {
            // SAFETY: the class was registered by this thread with this instance and any window
            // of it is destroyed above.
            let _ = unsafe { UnregisterClassW(self.class, Some(self.instance)) };
        }
        if self.com {
            // SAFETY: balances the successful `CoInitializeEx` on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// The two registrations whose failure `init_pump` reports with the system's code, as calls a
/// run can replace to make either one fail.
pub(super) struct Registrations {
    /// One `SetWinEventHook` for the event range `(min, max)`.
    pub(super) hook: fn(u32, u32) -> HWINEVENTHOOK,
    /// `RegisterClassW` for the class of the hidden window.
    pub(super) class: fn(&WNDCLASSW) -> u16,
}

impl Registrations {
    pub(super) const LIVE: Self = Self {
        hook: live_hook,
        class: live_class,
    };
}

fn live_hook(min: u32, max: u32) -> HWINEVENTHOOK {
    // SAFETY: `on_win_event` matches `WINEVENTPROC`; out-of-context hooks run it on this thread
    // from its message loop.
    unsafe {
        SetWinEventHook(
            min,
            max,
            None,
            Some(on_win_event),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        )
    }
}

fn live_class(class: &WNDCLASSW) -> u16 {
    // SAFETY: the caller's `class` is fully initialised and its pointers are `'static`.
    unsafe { RegisterClassW(class) }
}

/// Installs everything the hook thread needs; any failure makes the client unavailable.
pub(super) fn init_pump(
    registrations: &Registrations,
) -> Result<(PumpResources, PumpState), Win32CallError> {
    let mut resources = PumpResources {
        hooks: Vec::new(),
        window: HWND::default(),
        class: w!("TesseraWindowEvents"),
        instance: HINSTANCE::default(),
        class_registered: false,
        com: false,
    };
    // SAFETY: COM is initialised once per thread and balanced in `PumpResources::drop`.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(|e| fail_without_window(&e))?;
    resources.com = true;
    // SAFETY: the class id is a documented constant; the result is used on this thread only.
    let desktops: IVirtualDesktopManager =
        unsafe { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL) }
            .map_err(|e| fail_without_window(&e))?;

    // The ranges cover foreground, move/size start/end, minimize start/end,
    // show/hide/destroy, location and title change, (un)cloak.
    for (min, max) in [
        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
        (EVENT_SYSTEM_MOVESIZESTART, EVENT_SYSTEM_MOVESIZEEND),
        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
        (EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE),
        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
    ] {
        let hook = (registrations.hook)(min, max);
        if hook.is_invalid() {
            let code = windows::core::Error::from_thread().code().0 as u32;
            return Err(Win32CallError::from_code(code, "SetWinEventHook failed"));
        }
        resources.hooks.push(hook);
    }

    // SAFETY: a null module name asks for this process's module.
    let module = unsafe { GetModuleHandleW(None) }.map_err(|e| fail_without_window(&e))?;
    resources.instance = HINSTANCE(module.0);
    let class = WNDCLASSW {
        lpfnWndProc: Some(event_window_proc),
        hInstance: resources.instance,
        lpszClassName: resources.class,
        ..Default::default()
    };
    if (registrations.class)(&class) == 0 {
        // SAFETY: reads the calling thread's last-error value, set by the call above.
        let already_there = unsafe { GetLastError() } == ERROR_CLASS_ALREADY_EXISTS;
        if !already_there {
            let code = windows::core::Error::from_thread().code().0 as u32;
            return Err(Win32CallError::from_code(code, "RegisterClassW failed"));
        }
        // Another client in this process already registered the class (the
        // `smoke_windows` tests share one process): reuse it and leave its
        // lifetime to the registrar.
    } else {
        resources.class_registered = true;
    }
    // A never-shown top-level window: top-level windows receive the display broadcasts that
    // message-only windows do not.
    // SAFETY: the class was registered just above by this process.
    resources.window = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            resources.class,
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            None,
            None,
            Some(resources.instance),
            None,
        )
    }
    .map_err(|e| fail_without_window(&e))?;

    // SAFETY: a documented message name; the id is only compared in this thread's window procedure.
    let taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    TASKBAR_CREATED.set(taskbar_created);
    if taskbar_created != 0 {
        // An elevated Tessera would drop the broadcast of the shell, which runs at a lower
        // integrity level (UIPI), so the window asks for it. Best effort: a refusal only means
        // the restart goes unnoticed, as before.
        // SAFETY: the window is the one created above and the id was just registered.
        let _ = unsafe {
            ChangeWindowMessageFilterEx(resources.window, taskbar_created, MSGFLT_ALLOW, None)
        };
    }

    Ok((
        resources,
        PumpState {
            desktops,
            hotkeys: Vec::new(),
        },
    ))
}

/// The hook thread: build the resources, report readiness, then pump messages until `WM_QUIT`.
pub(super) fn pump_thread(
    sink: Arc<EventSink>,
    jobs: Receiver<Job>,
    announce: crate::pump::Announce<u32, Win32CallError>,
) {
    SINK.with(|slot| *slot.borrow_mut() = Some(sink));
    let (_resources, mut state) = match init_pump(&Registrations::LIVE) {
        Ok(parts) => parts,
        Err(error) => {
            announce.fail(error);
            return;
        }
    };
    let mut message = MSG::default();
    // Force the thread's message queue into existence before anyone posts to it.
    // SAFETY: `message` is a live, writable MSG.
    let _ = unsafe { PeekMessageW(&raw mut message, None, WM_USER, WM_USER, PM_NOREMOVE) };
    // SAFETY: `GetCurrentThreadId` has no preconditions.
    let id = unsafe { GetCurrentThreadId() };
    // If the caller already gave up (timed out waiting for init_pump), exit
    // before the message loop so _resources drops and unhooks everything.
    if !announce.announce(id) || !announce.keep(tessera_backend::timing::BACKEND_CALL_TIMEOUT) {
        return;
    }
    loop {
        // SAFETY: `message` is a live, writable MSG; -1 (error) and 0 (`WM_QUIT`) both stop.
        if unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 <= 0 {
            break;
        }
        match message.message {
            WM_APP => {
                for job in jobs.try_iter() {
                    job(&mut state);
                }
            }
            WM_HOTKEY => emit(WinEvent::Hotkey(message.wParam.0 as i32)),
            _ => {
                // SAFETY: `message` was filled by `GetMessageW` just above.
                let _ = unsafe { TranslateMessage(&raw const message) };
                // SAFETY: `message` was filled by `GetMessageW` and is translated on this thread.
                unsafe { DispatchMessageW(&raw const message) };
            }
        }
    }
    // End an active pick only after its hooks are released, before reporting loss.
    finish_pick(None);
    for id in state.hotkeys.drain(..) {
        // SAFETY: the id was registered on the hook thread with a null window.
        let _ = unsafe { UnregisterHotKey(None, id) };
    }
    tessera_backend::trace::log_lost_integration(
        crate::adapter::WINDOWS_SLUG,
        &"the hook thread ended: hook events are lost until the session is rebuilt",
    );
    emit(WinEvent::Lost);
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use windows::Win32::Foundation::GetLastError;
    use windows::core::PCWSTR;

    use super::*;

    /// What `GetLastError` said right after the refused call: the code the report must carry.
    static REFUSED_WITH: AtomicU32 = AtomicU32::new(0);

    fn remember_last_error() {
        // SAFETY: reads this thread's last-error value, set by the call just made.
        REFUSED_WITH.store(unsafe { GetLastError() }.0, Ordering::SeqCst);
    }

    /// A real `SetWinEventHook` the system refuses: an event range that ends before it starts.
    fn refused_hook(_min: u32, _max: u32) -> HWINEVENTHOOK {
        let hook = live_hook(u32::MAX, 0);
        remember_last_error();
        hook
    }

    /// A real `RegisterClassW` the system refuses: a class without a name.
    fn refused_class(class: &WNDCLASSW) -> u16 {
        let nameless = WNDCLASSW {
            lpszClassName: PCWSTR::null(),
            ..*class
        };
        let atom = live_class(&nameless);
        remember_last_error();
        atom
    }

    fn failure_of(registrations: &Registrations) -> Win32CallError {
        match init_pump(registrations) {
            Ok(_) => panic!("the forced failure must stop the start"),
            Err(error) => error,
        }
    }

    /// A start with the live calls works after a failed one; the COM object goes before the
    /// resources that uninitialise COM, as in `pump_thread`.
    fn assert_starts_clean() {
        let Ok((resources, state)) = init_pump(&Registrations::LIVE) else {
            panic!("the failed start left something behind");
        };
        drop(state);
        drop(resources);
    }

    #[test]
    fn a_refused_event_hook_is_reported_with_the_systems_code() {
        let error = failure_of(&Registrations {
            hook: refused_hook,
            ..Registrations::LIVE
        });
        let raw = REFUSED_WITH.load(Ordering::SeqCst);
        println!("EVIDENCE 4.1 SetWinEventHook raw_last_error={raw} reported={error:?}");
        assert_ne!(raw, 0, "the system gave a code");
        assert_eq!(
            error,
            Win32CallError::from_code(raw, "SetWinEventHook failed")
        );
        assert_starts_clean();
    }

    #[test]
    fn a_refused_window_class_is_reported_with_the_systems_code() {
        let error = failure_of(&Registrations {
            class: refused_class,
            ..Registrations::LIVE
        });
        let raw = REFUSED_WITH.load(Ordering::SeqCst);
        println!("EVIDENCE 4.1 RegisterClassW raw_last_error={raw} reported={error:?}");
        assert_ne!(raw, 0, "the system gave a code");
        assert_eq!(
            error,
            Win32CallError::from_code(raw, "RegisterClassW failed")
        );
        assert_starts_clean();
    }
}

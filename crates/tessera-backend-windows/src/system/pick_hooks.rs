// SPDX-License-Identifier: GPL-3.0-or-later
//! Event production and the hooks of a pick by click, on the hook thread.
use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::Instant;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::Accessibility::HWINEVENTHOOK;
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::WindowsAndMessaging::{
    CHILDID_SELF, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT, CallNextHookEx, ChildWindowFromPointEx,
    DefWindowProcW, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_SHOW,
    EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GA_ROOT,
    GetAncestor, GetDesktopWindow, GetPhysicalCursorPos, HC_ACTION, HHOOK, KBDLLHOOKSTRUCT,
    MSLLHOOKSTRUCT, OBJID_WINDOW, SPI_SETWORKAREA, SetWindowsHookExW, UnhookWindowsHookEx,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WM_SYSKEYDOWN, WM_XBUTTONDOWN, WM_XBUTTONUP, WindowFromPoint,
};

use super::conv::*;
use crate::error::Win32CallError;
use crate::events::{self, EventSink, HookEvent, Hooked};
use crate::pick::key_input;
use crate::types::{Hwnd, WinEvent};
use tessera_backend::facets::{PickButton, PickInput, PickMachine, PickStep};
use tessera_core::geometry::Point;
use tessera_core::rules::PickCandidate;

// ------------------------------------------------------------- event production

thread_local! {
    /// The sink of the hook thread: hook and window callbacks carry no user data.
    pub(super) static SINK: RefCell<Option<Arc<EventSink>>> = const { RefCell::new(None) };
}

pub(super) fn emit(event: WinEvent) {
    SINK.with(|sink| {
        if let Some(sink) = sink.borrow().as_ref() {
            sink.push(event);
        }
    });
}

// ------------------------------------------------------------------ pick by click

/// The hooks of the pick that runs on the hook thread, with the state that decides its inputs.
pub(super) struct PickRun {
    mouse: HHOOK,
    keyboard: HHOOK,
    pub(super) machine: PickMachine,
}

thread_local! {
    /// The id of the `TaskbarCreated` message the hook thread's window listens for (`0`: not
    /// registered): the shell broadcasts it to top-level windows when explorer restarts.
    pub(super) static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

thread_local! {
    /// The pick of the hook thread: low-level hook callbacks carry no user data, like `SINK`.
    pub(super) static PICK: RefCell<Option<PickRun>> = const { RefCell::new(None) };
}

pub(super) fn unhook(hook: HHOOK) {
    // SAFETY: the hook was returned by `SetWindowsHookExW` on this thread and is released once.
    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

/// Releases the hooks of the running pick without reporting its end; false when none ran.
pub(super) fn release_pick_hooks() -> bool {
    let Some(run) = PICK.take() else {
        return false;
    };
    unhook(run.mouse);
    unhook(run.keyboard);
    true
}

/// Ends the running pick: unhooks and reports `PickEnded(window)`; nothing when none runs.
pub(super) fn finish_pick(window: Option<Hwnd>) {
    if release_pick_hooks() {
        emit(WinEvent::PickEnded(window));
    }
}

/// Installs the mouse and keyboard hooks of a pick on the hook thread (its message loop is what
/// a low-level hook needs). A pick that already runs stays as it is.
pub(super) fn start_pick() -> Result<(), Win32CallError> {
    if PICK.with_borrow(Option::is_some) {
        return Ok(());
    }
    // SAFETY: a null module name asks for this process's module.
    let module = unsafe { GetModuleHandleW(None) }.map_err(|e| fail_without_window(&e))?;
    let instance = HINSTANCE(module.0);
    // SAFETY: `on_pick_mouse` matches `HOOKPROC`; a low-level hook runs it on this thread from
    // its message loop.
    let mouse = unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_pick_mouse), Some(instance), 0) }
        .map_err(|e| fail_without_window(&e))?;
    // SAFETY: as above, with `on_pick_key`.
    let keyboard =
        match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(on_pick_key), Some(instance), 0) } {
            Ok(hook) => hook,
            Err(error) => {
                unhook(mouse);
                return Err(fail_without_window(&error));
            }
        };
    PICK.set(Some(PickRun {
        mouse,
        keyboard,
        machine: PickMachine::default(),
    }));
    Ok(())
}

/// The top-level window the pick click names (physical pixels), if any.
pub(super) fn root_window_at(point: (i32, i32)) -> Option<Hwnd> {
    let pt = POINT {
        x: point.0,
        y: point.1,
    };
    // SAFETY: `WindowFromPoint` takes a plain point and returns a handle or null.
    let hit = unsafe { WindowFromPoint(pt) };
    let root = if hit.is_invalid() {
        None
    } else {
        // SAFETY: `GetAncestor` accepts any handle value.
        let root = unsafe { GetAncestor(hit, GA_ROOT) };
        (!root.is_invalid()).then(|| (from_hwnd(root), process_id_of(root)))
    };
    // SAFETY: `GetCurrentProcessId` takes no arguments.
    let own_pid = unsafe { GetCurrentProcessId() };
    // `WindowFromPoint` reports only hit-testable windows, so the hit is enabled.
    let hit = root.map(|(hwnd, process_id)| {
        (
            hwnd,
            PickCandidate {
                process_id,
                enabled: true,
            },
        )
    });
    crate::pick::pick_target(hit, stacked_at(pt), own_pid)
}

/// The process facts of the top-level window the z-order puts at `pt`, disabled ones included.
/// `ChildWindowFromPointEx` without `CWP_SKIPDISABLED` observes disabled windows as well as
/// enabled ones.
/// <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-childwindowfrompointex>
pub(super) fn stacked_at(pt: POINT) -> Option<PickCandidate> {
    // SAFETY: `GetDesktopWindow` takes no arguments.
    let desktop = unsafe { GetDesktopWindow() };
    // SAFETY: plain handle and point; the result is a handle or null.
    let top =
        unsafe { ChildWindowFromPointEx(desktop, pt, CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT) };
    if top.is_invalid() || top == desktop {
        return None;
    }
    // SAFETY: `IsWindowEnabled` accepts any window handle.
    let enabled = unsafe { IsWindowEnabled(top) }.as_bool();
    Some(PickCandidate {
        process_id: process_id_of(top),
        enabled,
    })
}

/// Runs one input through the pick; true when the hook swallows it.
pub(super) fn pick_input(input: PickInput) -> bool {
    let step = PICK.with_borrow_mut(|run| run.as_mut().map(|run| run.machine.step(input)));
    match step {
        None | Some(PickStep::Pass) => false,
        Some(PickStep::Swallow) => true,
        Some(PickStep::Clicked(point)) => {
            finish_pick(root_window_at(point));
            true
        }
        Some(PickStep::Cancelled) => {
            finish_pick(None);
            true
        }
    }
}

/// The `pick` meaning of a `WH_MOUSE_LL` message, if the pick cares (moves and wheel pass).
pub(super) fn mouse_input(message: u32, point: (i32, i32)) -> Option<PickInput> {
    Some(match message {
        WM_LBUTTONDOWN => PickInput::ButtonDown(PickButton::Left),
        WM_LBUTTONUP => PickInput::ButtonUp(PickButton::Left, point),
        WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
            PickInput::ButtonDown(PickButton::Other)
        }
        WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP => PickInput::ButtonUp(PickButton::Other, point),
        _ => return None,
    })
}

unsafe extern "system" fn on_pick_mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for `HC_ACTION`, `lparam` points to an `MSLLHOOKSTRUCT` valid for this call.
        let record = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let input = mouse_input(wparam.0 as u32, (record.pt.x, record.pt.y));
        if input.is_some_and(pick_input) {
            return LRESULT(1);
        }
    }
    // SAFETY: forwards the arguments this hook procedure received, unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

unsafe extern "system" fn on_pick_key(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN) {
        // SAFETY: for `HC_ACTION`, `lparam` points to a `KBDLLHOOKSTRUCT` valid for this call.
        let record = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if key_input(record.vkCode).is_some_and(pick_input) {
            return LRESULT(1);
        }
    }
    // SAFETY: forwards the arguments this hook procedure received, unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub(super) unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _thread: u32,
    _time: u32,
) {
    // Only events about a window itself, not about its accessible children or caret/cursor.
    if id_object != OBJID_WINDOW.0 || id_child != CHILDID_SELF as i32 {
        return;
    }
    let top_level = || {
        // SAFETY: `GetAncestor` accepts any handle value.
        !hwnd.is_invalid() && unsafe { GetAncestor(hwnd, GA_ROOT) } == hwnd
    };
    let Some(kind) = hook_event(event) else {
        return;
    };
    let manageable = || eligibility(hwnd);
    match events::win_event(
        kind,
        from_hwnd(hwnd),
        !hwnd.is_invalid(),
        top_level,
        manageable,
    ) {
        Some(Hooked::Report(WinEvent::DragStarted(window))) => {
            // The session can drain start and motion together, after the size already changed.
            emit(match frame_bounds_of(hwnd) {
                Ok(rect) => {
                    let mut at = POINT::default();
                    // SAFETY: at is writable for the call. DWM bounds also use physical pixels.
                    let pointer = unsafe { GetPhysicalCursorPos(&raw mut at) }
                        .ok()
                        .map(|()| Point::new(at.x, at.y));
                    WinEvent::DragStartedAt(window, raw_rect(rect), pointer)
                }
                Err(_) => WinEvent::DragStarted(window),
            });
        }
        Some(Hooked::Report(event)) => emit(event),
        Some(Hooked::Recheck { window, event }) => SINK.with(|sink| {
            if let Some(sink) = sink.borrow().as_ref() {
                sink.defer(window, event);
            }
        }),
        None => {}
    }
}

/// Compile-time proof that the host-testable constants in `events` are the OS ones.
const _: () = {
    assert!(events::WM_DISPLAYCHANGE == WM_DISPLAYCHANGE);
    assert!(events::WM_DPICHANGED == WM_DPICHANGED);
    assert!(events::WM_SETTINGCHANGE == WM_SETTINGCHANGE);
    assert!(events::SPI_SETWORKAREA == SPI_SETWORKAREA.0 as usize);
    assert!(
        crate::hotkeys::VK_ESCAPE
            == windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE.0 as u32
    );
};

/// The `events` meaning of a raw `SetWinEventHook` event code, if Tessera subscribes to it.
pub(super) fn hook_event(code: u32) -> Option<HookEvent> {
    Some(match code {
        EVENT_SYSTEM_FOREGROUND => HookEvent::Foreground,
        EVENT_OBJECT_SHOW => HookEvent::Show,
        EVENT_OBJECT_DESTROY => HookEvent::Destroy,
        EVENT_OBJECT_HIDE => HookEvent::Hide,
        EVENT_OBJECT_LOCATIONCHANGE => HookEvent::LocationChange,
        EVENT_SYSTEM_MINIMIZESTART => HookEvent::MinimizeStart,
        EVENT_SYSTEM_MINIMIZEEND => HookEvent::MinimizeEnd,
        EVENT_SYSTEM_MOVESIZESTART => HookEvent::MoveSizeStart,
        EVENT_SYSTEM_MOVESIZEEND => HookEvent::MoveSizeEnd,
        EVENT_OBJECT_CLOAKED => HookEvent::Cloaked,
        EVENT_OBJECT_UNCLOAKED => HookEvent::Uncloaked,
        EVENT_OBJECT_NAMECHANGE => HookEvent::NameChange,
        _ => return None,
    })
}

pub(super) unsafe extern "system" fn event_window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if events::is_display_change_message(message, wparam.0) {
        emit(WinEvent::DisplayChanged);
    }
    if events::is_shell_restart_message(message, TASKBAR_CREATED.get()) {
        emit(WinEvent::ShellRestarted);
    }
    // SAFETY: forwards the arguments this window procedure received, unchanged.
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}

/// Asks the running pick to give up at `now`; `None` when no pick runs.
pub(super) fn cancel_step(now: Instant) -> Option<PickStep> {
    PICK.with_borrow_mut(|run| run.as_mut().map(|run| run.machine.cancel(now)))
}

/// Cancels the running pick at `now` and ends it once the cancel grace has run out.
pub(super) fn cancel_pick_at(now: Instant) {
    if cancel_step(now) == Some(PickStep::Cancelled) {
        finish_pick(None);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tessera_backend::facets::{CANCEL_GRACE, PickButton, PickInput, PickMachine};
    use tessera_backend::operation::Clock;
    use tessera_backend_test_support::FakeClock;
    use windows::Win32::UI::WindowsAndMessaging::HHOOK;

    use super::{PICK, PickRun, SINK, cancel_pick_at, release_pick_hooks};
    use crate::client::Win32Client;
    use crate::events::EventSink;
    use crate::system::SystemWin32Client;
    use crate::types::WinEvent;

    #[test]
    fn a_cancel_waiting_for_a_release_gives_up_at_the_grace_deadline_of_the_clients_clock() {
        let clock = FakeClock::new();
        let client = SystemWin32Client::new(Arc::new(clock.clone())).expect("client");
        let mut machine = PickMachine::default();
        machine.step(PickInput::ButtonDown(PickButton::Left));
        client
            .on_pump(move |_| {
                PICK.with_borrow_mut(|run| {
                    *run = Some(PickRun {
                        mouse: HHOOK::default(),
                        keyboard: HHOOK::default(),
                        machine,
                    });
                });
                Ok(())
            })
            .expect("seed");
        let running = || {
            client
                .on_pump(|_| Ok(PICK.with_borrow(Option::is_some)))
                .expect("read")
        };

        client.cancel_pick().expect("cancel");
        assert!(running());
        clock.advance(CANCEL_GRACE);
        client.cancel_pick().expect("cancel");
        assert!(!running());
    }

    #[test]
    fn a_cancel_at_the_grace_deadline_ends_a_pick_without_a_client_or_session() {
        let clock = FakeClock::new();
        let mut machine = PickMachine::default();
        machine.step(PickInput::ButtonDown(PickButton::Left));
        PICK.with_borrow_mut(|run| {
            *run = Some(PickRun {
                mouse: HHOOK::default(),
                keyboard: HHOOK::default(),
                machine,
            });
        });

        cancel_pick_at(clock.now());
        assert!(PICK.with_borrow(Option::is_some));
        clock.advance(CANCEL_GRACE);
        cancel_pick_at(clock.now());
        assert!(PICK.with_borrow(Option::is_none));
    }

    struct ResetPick;
    impl Drop for ResetPick {
        fn drop(&mut self) {
            SINK.with(|slot| *slot.borrow_mut() = None);
            PICK.with_borrow_mut(|run| *run = None);
        }
    }

    #[test]
    fn timeout_cancel_clears_pick_before_emitting_and_ignores_duplicate_cancel() {
        let _reset = ResetPick;
        let clock = FakeClock::new();
        let sink = Arc::new(EventSink::default());
        sink.set_waker(|| {
            assert!(
                PICK.with_borrow(Option::is_none),
                "hooks must be released before PickEnded is published"
            );
        });
        SINK.with(|slot| *slot.borrow_mut() = Some(Arc::clone(&sink)));
        PICK.with_borrow_mut(|run| {
            *run = Some(PickRun {
                mouse: HHOOK::default(),
                keyboard: HHOOK::default(),
                machine: PickMachine::default(),
            });
        });

        cancel_pick_at(clock.now());
        assert!(PICK.with_borrow(Option::is_none));
        assert!(!release_pick_hooks());
        cancel_pick_at(clock.now());
        assert_eq!(sink.take(), vec![WinEvent::PickEnded(None)]);
    }
}

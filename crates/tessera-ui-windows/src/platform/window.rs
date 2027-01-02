// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 preferences window: thin `windows-reactor` shell over [`WinUiApp`] and the core
//! [`WindowController`](tessera_ui::preferences::window_controller::WindowController).
//!
//! All section, page, search, toast, question, timer, focus and Escape decisions live in
//! `tessera-ui`; this module only draws the trees with Fluent controls, manages native Win32 frame
//! constraints, and bridges reactor messages to [`WinUiApp`].

use tessera_ui::preferences::PreferencesWindowPolicy;
use tessera_ui::toolkit::layout::{Size, WindowSpec};
use tessera_ui_platform_windows::guard::guarded_winui;
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GW_OWNER, GWL_STYLE, GetClassNameW, GetPropW, GetWindow, GetWindowLongPtrW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, MINMAXINFO, RemovePropW, SC_MAXIMIZE,
    SW_HIDE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetPropW,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED,
    WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_NCDESTROY, WM_SYSCOMMAND, WS_MAXIMIZEBOX,
};
use windows::core::{BOOL, w};

use crate::preferences::window::{RemoteEvent, send_remote, send_to};

/// The titles of the windows the reactor makes for itself (notification icon, flyout host):
/// none of them is the preferences window.
const INTERNAL_TITLES: [&str; 2] = ["windows-notifyicon", "TransientMenuHost"];

/// The subclass id of the preferences window's own procedure.
const PREFERENCES_SUBCLASS: usize = 0x5445_5342;
const PICTURE_OBSERVER_ONLY: usize = 2;

/// The window property that marks a handle whose subclass and frame are already set.
const PREPARED_PROPERTY: windows::core::PCWSTR = w!("TesseraPreferencesWindow");

/// Gives the window its tray lifecycle and its core size: the close box hides it (`SW_HIDE`)
/// instead of destroying it, and the frame keeps the fixed width. Runs on the UI thread after the
/// native window exists.
pub(crate) fn prepare_preferences_window(secondary: bool) {
    guarded_winui("winui window", (), || attach_preferences_window(secondary))
}

pub(crate) fn observe_picture_window(hwnd: HWND, secondary: bool) -> bool {
    // SAFETY: the handle names a live window of this process.
    if !unsafe { GetPropW(hwnd, PREPARED_PROPERTY) }.0.is_null() {
        return true;
    }
    // SAFETY: this installs the same subclass that the preferences window later prepares.
    unsafe {
        SetWindowSubclass(
            hwnd,
            Some(preferences_window_proc),
            PREFERENCES_SUBCLASS,
            PICTURE_OBSERVER_ONLY | usize::from(secondary),
        )
        .as_bool()
    }
}

/// Subclasses the window once per handle, so a window recreated by a later start gets its own
/// subclass and policy, and takes the maximize box away before the first frame offers it.
fn attach_preferences_window(secondary: bool) {
    let Some(window) = surface_window(secondary) else {
        return;
    };
    // SAFETY: plain query of this window's property list.
    if !unsafe { GetPropW(window, PREPARED_PROPERTY) }.0.is_null() {
        return;
    }
    // The value is an address-shaped token that is never dereferenced.
    let marker = HANDLE(std::ptr::without_provenance_mut(if secondary {
        2
    } else {
        1
    }));
    // SAFETY: the marker lives on this window and `WM_NCDESTROY` removes it.
    let _ = unsafe { SetPropW(window, PREPARED_PROPERTY, Some(marker)) };
    // SAFETY: `window` is this process's live top-level window on this thread; `WM_NCDESTROY`
    // removes the subclass.
    let _ = unsafe {
        SetWindowSubclass(
            window,
            Some(preferences_window_proc),
            PREFERENCES_SUBCLASS,
            usize::from(secondary),
        )
    };
    remove_maximize_box(window);
    if !secondary {
        apply_preferences_size(window, None);
    }
    move_into_work_area(window);
}

/// Moves the window, and lowers one that is taller, so that its visible frame stands inside the
/// work area of its monitor. Windows cascades a new window, and on a short screen its foot would
/// open under the taskbar.
fn move_into_work_area(hwnd: HWND) {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut outer, mut frame) = (RECT::default(), RECT::default());
    // SAFETY: plain queries about the live window into valid out-structures of the sizes given.
    let read = unsafe {
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info).as_bool()
            && GetWindowRect(hwnd, &mut outer).is_ok()
            && DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut frame).cast(),
                std::mem::size_of::<RECT>() as u32,
            )
            .is_ok()
    };
    if !read {
        return;
    }
    let work = info.rcWork;
    let by = (
        PreferencesWindowPolicy::inward((frame.left, frame.right), (work.left, work.right)),
        PreferencesWindowPolicy::inward((frame.top, frame.bottom), (work.top, work.bottom)),
    );
    let tall = frame.bottom - frame.top;
    let over = tall - PreferencesWindowPolicy::within(tall, work.bottom - work.top);
    if by == (0, 0) && over == 0 {
        return;
    }
    // SAFETY: the flags keep the stacking and the activation of the live window.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            outer.left + by.0,
            outer.top + by.1,
            outer.right - outer.left,
            outer.bottom - outer.top - over,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}
/// The top-level window of this process: the preferences window the reactor just published.
pub(crate) fn preferences_window() -> Option<HWND> {
    surface_window(false)
}

struct Search {
    secondary: bool,
    found: Option<HWND>,
}

pub(crate) fn surface_window(secondary: bool) -> Option<HWND> {
    let mut found = Search {
        secondary,
        found: None,
    };
    // SAFETY: the callback only reads what `EnumWindows` passes and stores one handle.
    let _ = unsafe {
        EnumWindows(
            Some(collect_process_window),
            LPARAM((&raw mut found) as isize),
        )
    };
    found.found
}

unsafe extern "system" fn collect_process_window(hwnd: HWND, param: LPARAM) -> BOOL {
    // SAFETY: `param` carries the `Search` of `surface_window`, which lives through this call.
    let found = unsafe { &mut *(param.0 as *mut Search) };
    // SAFETY: plain queries about `hwnd`, the window being enumerated.
    let ours = unsafe {
        let mut process = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&raw mut process));
        let mut class = [0u16; 64];
        let len = GetClassNameW(hwnd, &mut class) as usize;
        let mut title = [0u16; 32];
        // Read without a message: `GetWindowTextW` waits on the thread of a window of this
        // process, and the loop that asked a question waits on this one.
        let title_len =
            windows::Win32::UI::WindowsAndMessaging::InternalGetWindowText(hwnd, &mut title).max(0)
                as usize;
        let title = String::from_utf16_lossy(&title[..title_len]);
        !INTERNAL_TITLES.contains(&title.as_str())
            && process == GetCurrentProcessId()
            && GetWindow(hwnd, GW_OWNER).is_err()
            && String::from_utf16_lossy(&class[..len]) != "TesseraRuntime"
    };
    if ours {
        // SAFETY: read the role attached to this process window during its first layout.
        let role = unsafe { GetPropW(hwnd, PREPARED_PROPERTY) }.0 as usize;
        if role == 0 {
            found.found.get_or_insert(hwnd);
            return BOOL(1);
        }
        if (role == 2) != found.secondary {
            return BOOL(1);
        }
        found.found = Some(hwnd);
        BOOL(0)
    } else {
        BOOL(1)
    }
}

/// The DPI the window draws at; 96 when Windows cannot read it.
fn window_dpi(hwnd: HWND) -> u32 {
    // SAFETY: plain query about the live window.
    unsafe { GetDpiForWindow(hwnd) }.max(96)
}

/// The work area of the monitor that holds `hwnd`, in logical pixels.
fn work_area(hwnd: HWND, dpi: u32) -> Size {
    let mut info = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid out-pointer with `cbSize` set.
    let monitor = unsafe { MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) };
    // SAFETY: `info` is the valid out-pointer filled from the window's monitor.
    if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
        Size {
            width: logical(info.rcWork.right - info.rcWork.left, dpi),
            height: logical(info.rcWork.bottom - info.rcWork.top, dpi),
        }
    } else {
        Size {
            width: WindowSpec::PREFERENCES.width(),
            height: WindowSpec::PREFERENCES.height(),
        }
    }
}

/// `dips` in physical pixels at `dpi`, rounded.
fn physical(dips: u32, dpi: u32) -> i32 {
    i32::try_from((i64::from(dips) * i64::from(dpi) + 48) / 96).unwrap_or(i32::MAX)
}

/// `pixels` in logical pixels at `dpi`, rounded.
fn logical(pixels: i32, dpi: u32) -> u32 {
    u32::try_from((i64::from(pixels.max(0)) * 96 + i64::from(dpi) / 2) / i64::from(dpi))
        .unwrap_or(0)
}

/// The window's visible frame in physical pixels: what the reader sees, without the drop shadow.
fn visible_frame(hwnd: HWND) -> Option<(i32, i32)> {
    let mut frame = RECT::default();
    // SAFETY: `frame` is a valid out-structure for the DWM bounds.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut frame).cast(),
            std::mem::size_of::<RECT>() as u32,
        )
    }
    .ok()?;
    Some((frame.right - frame.left, frame.bottom - frame.top))
}

/// The window's outer size in physical pixels: `GetWindowRect`, the drop shadow included.
fn outer_size(hwnd: HWND) -> Option<(i32, i32)> {
    let mut outer = RECT::default();
    // SAFETY: `outer` is a valid out-structure.
    unsafe { GetWindowRect(hwnd, &mut outer) }.ok()?;
    Some((outer.right - outer.left, outer.bottom - outer.top))
}

/// What the outer rectangle adds to the visible frame, in physical pixels.
fn shadow_size(hwnd: HWND) -> (i32, i32) {
    let frame = visible_frame(hwnd)
        .or_else(|| outer_size(hwnd))
        .unwrap_or_default();
    let outer = outer_size(hwnd).unwrap_or(frame);
    (outer.0 - frame.0, outer.1 - frame.1)
}

/// Takes the maximize box away: the title bar offers no maximize control, and the system keeps
/// the window out of the maximized state.
fn remove_maximize_box(hwnd: HWND) {
    // SAFETY: plain style query about the live window.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) };
    // SAFETY: the style read above belongs to this live window.
    let _ = unsafe { SetWindowLongPtrW(hwnd, GWL_STYLE, style & !(WS_MAXIMIZEBOX.0 as isize)) };
    // SAFETY: the flags redraw the frame for the new style without moving or resizing the window.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

/// Applies the core's size to the window's visible frame: the fixed width, and the fitted height
/// or what the core keeps of `outer_height`, the one the window has in physical pixels.
fn apply_preferences_size(hwnd: HWND, outer_height: Option<i32>) {
    let dpi = window_dpi(hwnd);
    let work = work_area(hwnd, dpi);
    let policy = PreferencesWindowPolicy::for_work_area(work);
    let spec = WindowSpec::PREFERENCES;
    let shadow = shadow_size(hwnd);
    let own = outer_height.map(|outer| logical(outer - shadow.1, dpi));
    let height = own.map_or(spec.fit(work).height, |own| spec.keep_height(own, work));
    // A height that stays keeps its pixels: logical ones would round it.
    let outer_height = outer_height
        .filter(|_| own == Some(height))
        .unwrap_or_else(|| physical(height, dpi) + shadow.1);
    // SAFETY: `hwnd` is the live window; the flags keep its place and stacking.
    let _ = unsafe {
        SetWindowPos(
            hwnd,
            None,
            0,
            0,
            physical(policy.fixed_width, dpi) + shadow.0,
            outer_height,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    };
}

/// Sets the track sizes the reader's resize obeys: the width cannot change, and the height keeps
/// the core's least and the work area's most.
fn confine_track_sizes(hwnd: HWND, lparam: LPARAM) {
    if lparam.0 == 0 {
        return;
    }
    let dpi = window_dpi(hwnd);
    let work = work_area(hwnd, dpi);
    let policy = PreferencesWindowPolicy::for_work_area(work);
    let spec = WindowSpec::PREFERENCES;
    let shadow = shadow_size(hwnd);
    let width = physical(policy.fixed_width, dpi) + shadow.0;
    let least = physical(spec.fit_min_height(work), dpi) + shadow.1;
    let most = physical(work.height, dpi) + shadow.1;
    // SAFETY: `WM_GETMINMAXINFO` carries a live `MINMAXINFO` pointer in `lparam`.
    let info = unsafe { &mut *(lparam.0 as *mut MINMAXINFO) };
    info.ptMinTrackSize.x = width;
    info.ptMaxTrackSize.x = width;
    info.ptMinTrackSize.y = least;
    info.ptMaxTrackSize.y = most;
    info.ptMaxSize.x = width;
    info.ptMaxSize.y = most;
}

/// The preferences window's own procedure: the tray lifecycle, the fixed frame, and the refused
/// maximize.
unsafe extern "system" fn preferences_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass: usize,
    data: usize,
) -> LRESULT {
    crate::peers::tree::picture_window_message(hwnd, msg, wparam.0);
    if msg == WM_DPICHANGED {
        send_to(data & 1 != 0, RemoteEvent::Scale);
    }
    if data & PICTURE_OBSERVER_ONLY != 0 {
        if msg == WM_NCDESTROY {
            // SAFETY: this window is being destroyed and the subclass is still installed.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(preferences_window_proc), subclass);
            }
        }
        // SAFETY: the observation-only subclass does not change the window's behavior.
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }
    if data != 0 && msg != WM_NCDESTROY {
        if msg == WM_CLOSE {
            send_to(true, RemoteEvent::Closed);
            return LRESULT(0);
        }
        // SAFETY: the secondary surface uses its own client size and native resizing.
        return unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    }
    match msg {
        WM_CLOSE => match tessera_ui_platform_windows::shell::lifetime::current().on_close() {
            tessera_ui::preferences::window_actions::WindowClose::Hide => {
                // SAFETY: `hwnd` is the window this subclass is attached to; the hide keeps it
                // alive behind the notification area.
                let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
                send_remote(RemoteEvent::Closed);
                LRESULT(0)
            }
            // SAFETY: forwards the window's own message unchanged; the reactor tray holds the run.
            tessera_ui::preferences::window_actions::WindowClose::Destroy => unsafe {
                DefSubclassProc(hwnd, msg, wparam, lparam)
            },
        },
        WM_SYSCOMMAND if (wparam.0 as u32 & 0xFFF0) == SC_MAXIMIZE => LRESULT(0),
        WM_GETMINMAXINFO => {
            // SAFETY: forwards the window's own message unchanged.
            let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            confine_track_sizes(hwnd, lparam);
            result
        }
        // The end of a drag too: a monitor of the same scale sends neither of the others.
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_EXITSIZEMOVE => {
            let scaled = if msg == WM_DPICHANGED {
                // SAFETY: this message carries the window's rectangle at the new scale in `lparam`.
                unsafe { (lparam.0 as *const RECT).as_ref() }.map(|rect| rect.bottom - rect.top)
            } else {
                None
            };
            // SAFETY: forwards the window's own message unchanged.
            let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
            // SAFETY: plain query about the live window.
            let minimized = unsafe { IsIconic(hwnd) }.as_bool();
            // A minimized window shows no height that it could keep.
            if !minimized && let Some(height) = scaled.or_else(|| Some(outer_size(hwnd)?.1)) {
                apply_preferences_size(hwnd, Some(height));
            }
            result
        }
        WM_NCDESTROY => {
            // SAFETY: the window is going away; drop the subclass and let the destroy reach the
            // window's own procedure.
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(preferences_window_proc), subclass);
                let _ = RemovePropW(hwnd, PREPARED_PROPERTY);
                DefSubclassProc(hwnd, msg, wparam, lparam)
            }
        }
        // SAFETY: forwards the window's own message unchanged.
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, MSG, PM_REMOVE, PeekMessageW, WINDOW_EX_STYLE,
        WS_OVERLAPPED,
    };
    use windows::core::w;

    #[test]
    fn a_window_taller_than_the_work_area_is_lowered_into_it() {
        use super::{
            DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute, GetMonitorInfoW, GetWindowRect,
            MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, RECT,
        };
        use windows::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext,
        };
        use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CYSCREEN, WS_POPUP};

        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (mut outer, mut frame) = (RECT::default(), RECT::default());
        // SAFETY: a plain top-level window that is never shown, made, read and destroyed on this
        // thread; the out-structures are valid and of the sizes given.
        unsafe {
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("tall"),
                WS_POPUP,
                0,
                0,
                300,
                GetSystemMetrics(SM_CYSCREEN) + 200,
                None,
                None,
                None,
                None,
            )
            .expect("a window of this thread");
            super::move_into_work_area(window);
            let read = GetMonitorInfoW(
                MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST),
                &mut info,
            )
            .as_bool()
                && GetWindowRect(window, &mut outer).is_ok();
            let composed = DwmGetWindowAttribute(
                window,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut frame).cast(),
                std::mem::size_of::<RECT>() as u32,
            );
            let _ = DestroyWindow(window);
            // The preferences window never opens in a session without a desktop.
            if let Err(error) = composed {
                tessera_ui_test_support::test_support::test_env::exit_unrun(
                    "a_window_taller_than_the_work_area_is_lowered_into_it",
                    "a logged-on desktop",
                    &format!("Windows gives no visible frame: {error}"),
                );
            }
            assert!(read, "the window and its monitor are read");
        }
        let work = info.rcWork;
        assert!(
            outer.top >= work.top && outer.bottom <= work.bottom,
            "{outer:?} stands outside {work:?}"
        );
        assert_eq!(outer.right - outer.left, 300, "the width stays");
    }

    #[test]
    fn finding_the_window_waits_on_no_thread_of_this_process() {
        let (made, window_made) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        // A top-level window whose thread waits without pumping, as the loop does while a
        // question is open.
        let owner = std::thread::spawn(move || {
            // SAFETY: a plain top-level `STATIC` window owned by this thread.
            let window = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!("busy"),
                    WS_OVERLAPPED,
                    0,
                    0,
                    10,
                    10,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .expect("a window of this thread");
            made.send(()).expect("the test waits");
            let _ = released.recv();
            let mut message = MSG::default();
            // SAFETY: drains this thread's queue (and a message another thread sent) into `message`.
            while unsafe { PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE) }.as_bool() {}
            // SAFETY: the window belongs to this thread.
            let _ = unsafe { DestroyWindow(window) };
        });
        window_made.recv().expect("the window is made");

        let (done, finished) = mpsc::channel();
        std::thread::spawn(move || {
            let found = super::preferences_window().map(|window: HWND| window.0 as isize);
            let _ = done.send(found);
        });
        let answered = finished.recv_timeout(Duration::from_secs(5));
        release.send(()).expect("the owner waits");
        owner.join().expect("the owner ends");
        assert!(
            answered.is_ok(),
            "the search waited on the thread of a window it read"
        );
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Win32 conversions, thin safe call wrappers and window queries.
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::OnceLock;

use windows::Win32::Foundation::{
    CloseHandle, ERROR_SUCCESS, GetLastError, HANDLE, HWND, LPARAM, POINT, RECT, SetLastError,
    WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::MapWindowPoints;
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GA_ROOT, GW_OWNER, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW,
    GetClientRect, GetShellWindow, GetSystemMetrics, GetWindow, GetWindowLongPtrW, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow,
    IsWindowVisible, IsZoomed, MINMAXINFO, SM_CXMAXTRACK, SM_CYMAXTRACK, SMTO_ABORTIFHUNG,
    SMTO_BLOCK, SendMessageTimeoutW, WM_GETMINMAXINFO, WM_GETTEXTLENGTH, WS_DISABLED,
    WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{BOOL, GUID};

use crate::eligibility::WindowTraits;
use crate::error::Win32CallError;
use crate::types::{DesktopGuid, Hwnd, RawRect, ShowState, Win32WindowMetadata};
use tessera_core::rules::Eligibility;
use tessera_core::rules::TitleKnowledge;

// ---------------------------------------------------------------- conversions

pub(super) fn to_hwnd(hwnd: Hwnd) -> HWND {
    HWND(hwnd.raw() as usize as *mut c_void)
}

pub(super) fn from_hwnd(hwnd: HWND) -> Hwnd {
    Hwnd::new(hwnd.0 as usize as u64)
}

pub(super) fn raw_rect(rect: RECT) -> RawRect {
    RawRect::new(rect.left, rect.top, rect.right, rect.bottom)
}

pub(super) fn desktop_guid(guid: GUID) -> Option<DesktopGuid> {
    if guid == GUID::zeroed() {
        return None; // pinned to all desktops, or not placed yet
    }
    Some(DesktopGuid::new(guid.to_u128().to_be_bytes()))
}

/// Classifies a failed call on `hwnd`; a window that no longer exists is never a UIPI refusal.
pub(super) fn fail(hwnd: HWND, error: &windows::core::Error) -> Win32CallError {
    Win32CallError::from_failure(
        from_hwnd(hwnd),
        window_exists(hwnd),
        error.code().0 as u32,
        error.message(),
    )
}

/// Classifies a failure that names no window.
pub(super) fn fail_without_window(error: &windows::core::Error) -> Win32CallError {
    Win32CallError::from_code(error.code().0 as u32, error.message())
}

// ------------------------------------------------------- thin safe call wrappers

pub(super) fn window_is_visible(hwnd: HWND) -> bool {
    // SAFETY: `IsWindowVisible` accepts any handle value.
    unsafe { IsWindowVisible(hwnd) }.as_bool()
}

pub(super) fn window_exists(hwnd: HWND) -> bool {
    // SAFETY: `IsWindow` accepts any handle value, including stale or null ones.
    unsafe { IsWindow(Some(hwnd)) }.as_bool()
}

/// Best-effort: a window whose destruction is under way can still pass this (see
/// `EventSink::enumerate`).
pub(super) fn is_live_top_level(hwnd: HWND) -> bool {
    // SAFETY: `GetAncestor` accepts any handle value, including stale or null ones.
    window_exists(hwnd) && unsafe { GetAncestor(hwnd, GA_ROOT) } == hwnd
}

/// Whether Tessera would list the window: what a snapshot keeps of `EnumWindows`.
pub(super) fn eligibility(hwnd: HWND) -> Eligibility {
    // SAFETY: `GetShellWindow` has no preconditions.
    window_traits(hwnd, unsafe { GetShellWindow() })
        .facts()
        .eligibility()
}

pub(super) fn show_state_of(hwnd: HWND) -> ShowState {
    // SAFETY: `IsIconic` and `IsZoomed` accept any handle value.
    let (iconic, zoomed) = unsafe { (IsIconic(hwnd).as_bool(), IsZoomed(hwnd).as_bool()) };
    if iconic {
        ShowState::Minimized
    } else if zoomed {
        ShowState::Maximized
    } else {
        ShowState::Normal
    }
}

pub(super) fn window_rect_of(hwnd: HWND) -> windows::core::Result<RECT> {
    let mut rect = RECT::default();
    // SAFETY: `rect` is a live, writable RECT for the whole call.
    unsafe { GetWindowRect(hwnd, &raw mut rect) }?;
    Ok(rect)
}

pub(super) fn frame_bounds_of(hwnd: HWND) -> windows::core::Result<RECT> {
    let mut rect = RECT::default();
    // SAFETY: the pointer and size describe `rect`, which outlives the call.
    unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&raw mut rect).cast::<c_void>(),
            size_of::<RECT>() as u32,
        )
    }?;
    Ok(rect)
}

pub(super) fn is_cloaked(hwnd: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: the pointer and size describe `cloaked`, which outlives the call.
    let read = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&raw mut cloaked).cast::<c_void>(),
            size_of::<u32>() as u32,
        )
    };
    read.is_ok() && cloaked != 0
}

pub(super) fn window_text(hwnd: HWND) -> String {
    // SAFETY: both calls accept any handle; the buffer is `len + 1` writable u16 as passed.
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    let Ok(len) = usize::try_from(len) else {
        return String::new();
    };
    if len == 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; len + 1];
    // SAFETY: `GetWindowTextW` writes at most `buffer.len()` u16 into the live `buffer`.
    let copied = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(copied).unwrap_or(0)])
}

pub(super) fn class_name(hwnd: HWND) -> String {
    let mut buffer = [0u16; 256];
    // SAFETY: the slice is writable for its stated length.
    let copied = unsafe { GetClassNameW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(copied).unwrap_or(0)])
}

pub(super) fn process_id_of(hwnd: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: `pid` is a live, writable u32 for the whole call.
    unsafe { GetWindowThreadProcessId(hwnd, Some(&raw mut pid)) };
    pid
}

pub(super) fn ex_style(hwnd: HWND) -> u32 {
    // SAFETY: `GetWindowLongPtrW` accepts any handle value.
    (unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) }) as u32
}

pub(super) fn window_metadata(hwnd: HWND) -> Win32WindowMetadata {
    // SAFETY: `GetWindowLongPtrW` accepts any handle value.
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    let extended_style = ex_style(hwnd);
    // SAFETY: `GetWindow` accepts any handle value.
    let owner = unsafe { GetWindow(hwnd, GW_OWNER) }
        .ok()
        .filter(|owner| !owner.is_invalid());
    let client_rect = client_bounds_of(hwnd);
    let (minimum_size, maximum_size) =
        client_rect.map_or((None, None), |client| track_limits(hwnd, client));

    Win32WindowMetadata {
        client_rect,
        transient_for: owner.map(from_hwnd),
        window_type: Some(if extended_style & WS_EX_TOOLWINDOW.0 != 0 {
            tessera_backend::facets::WindowType::Utility
        } else if owner.is_some() && style & WS_POPUP.0 != 0 {
            tessera_backend::facets::WindowType::Dialog
        } else {
            tessera_backend::facets::WindowType::Normal
        }),
        accepts_input: Some(style & WS_DISABLED.0 == 0 && extended_style & WS_EX_NOACTIVATE.0 == 0),
        minimum_size,
        maximum_size,
    }
}

fn client_bounds_of(hwnd: HWND) -> Option<RawRect> {
    let mut client = RECT::default();
    // SAFETY: `client` is a live writable RECT.
    unsafe { GetClientRect(hwnd, &mut client) }.ok()?;
    let mut corners = [
        POINT {
            x: client.left,
            y: client.top,
        },
        POINT {
            x: client.right,
            y: client.bottom,
        },
    ];
    // SAFETY: both points are live and writable. Two points let Win32 map mirrored rectangles.
    let mapped = unsafe {
        SetLastError(ERROR_SUCCESS);
        MapWindowPoints(Some(hwnd), None, &mut corners) != 0 || GetLastError() == ERROR_SUCCESS
    };
    mapped.then(|| RawRect::new(corners[0].x, corners[0].y, corners[1].x, corners[1].y))
}

/// Sends `message` to another thread's window within the shared read timeout; `None` when the
/// window did not answer in time.
///
/// # Safety
///
/// A pointer in `lparam` must stay valid and writable until the call returns.
unsafe fn send_bounded(hwnd: HWND, message: u32, lparam: LPARAM) -> Option<usize> {
    let mut reply = 0usize;
    // SAFETY: `reply` is live for the whole call; the caller vouches for `lparam`.
    let answered = unsafe {
        SendMessageTimeoutW(
            hwnd,
            message,
            WPARAM(0),
            lparam,
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            tessera_backend::timing::TITLE_READ_TIMEOUT_MS,
            Some(&raw mut reply),
        )
    };
    (answered.0 != 0).then_some(reply)
}

/// The declared client-area limits, from one bounded `WM_GETMINMAXINFO` round trip.
fn track_limits(
    hwnd: HWND,
    client: RawRect,
) -> (
    Option<tessera_backend::facets::MinimumClientSize>,
    Option<tessera_backend::facets::MaximumClientSize>,
) {
    let mut info = MINMAXINFO::default();
    // SAFETY: `info` is live and writable through the synchronous, bounded message call.
    if unsafe { send_bounded(hwnd, WM_GETMINMAXINFO, LPARAM((&raw mut info) as isize)) }.is_none() {
        return (None, None);
    }
    let Ok(outer) = window_rect_of(hwnd) else {
        return (None, None);
    };
    let frame_width = (i64::from(outer.right) - i64::from(outer.left))
        - (i64::from(client.right) - i64::from(client.left));
    let frame_height = (i64::from(outer.bottom) - i64::from(outer.top))
        - (i64::from(client.bottom) - i64::from(client.top));
    // A default track size is smaller than the frame (a zero height, say): that axis is no
    // minimum, not a failed read of the other one.
    let axis = |track: i32, frame: i64| u32::try_from(i64::from(track) - frame).unwrap_or(0);
    let (min_width, min_height) = (
        axis(info.ptMinTrackSize.x, frame_width),
        axis(info.ptMinTrackSize.y, frame_height),
    );
    let minimum =
        (min_width != 0 || min_height != 0).then_some(tessera_backend::facets::MinimumClientSize {
            width: min_width,
            height: min_height,
        });
    // SAFETY: `GetSystemMetrics` takes no pointers.
    let system_default = unsafe {
        (
            GetSystemMetrics(SM_CXMAXTRACK),
            GetSystemMetrics(SM_CYMAXTRACK),
        )
    };
    let maximum = crate::types::declared_maximum(
        (info.ptMaxTrackSize.x, info.ptMaxTrackSize.y),
        (frame_width, frame_height),
        system_default,
    );
    (minimum, maximum)
}

/// Closes a process or token handle on drop.
pub(super) struct OwnedHandle(HANDLE);

impl OwnedHandle {
    pub(super) fn new(handle: HANDLE) -> Self {
        Self(handle)
    }

    pub(super) fn handle(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by `OpenProcess`/`OpenProcessToken` and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Whether a failed `OpenProcess`/`OpenProcessToken` means the target outranks us: only an
/// access refusal does; any other failure (the process is gone) does not.
pub(super) fn outranks_us(error: &windows::core::Error) -> bool {
    Win32CallError::from_failure(Hwnd::new(0), true, error.code().0 as u32, String::new())
        == Win32CallError::AccessDenied
}

/// Whether `pid` runs elevated. A process whose limited query or token is refused outranks us
/// (protected, SYSTEM or higher integrity), so refusal counts as elevated.
pub(super) fn process_is_elevated(pid: u32) -> bool {
    // SAFETY: `OpenProcess` takes plain values; the returned handle is owned by the guard.
    let process = match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(handle) => OwnedHandle(handle),
        Err(error) => return outranks_us(&error),
    };
    let mut token = HANDLE::default();
    // SAFETY: `process.0` is a live handle and `token` a writable HANDLE.
    if let Err(error) = unsafe { OpenProcessToken(process.0, TOKEN_QUERY, &raw mut token) } {
        return outranks_us(&error);
    }
    let token = OwnedHandle(token);
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0u32;
    // SAFETY: the pointer and size describe `elevation`; `returned` is writable.
    let read = unsafe {
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&raw mut elevation).cast::<c_void>()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &raw mut returned,
        )
    };
    read.is_ok() && elevation.TokenIsElevated != 0
}

/// Whether UIPI keeps Tessera from moving a window of `pid`: it is elevated and Tessera is not.
/// Our own windows never outrank us.
pub(super) fn process_outranks_us(pid: u32) -> bool {
    static SELF_ELEVATED: OnceLock<bool> = OnceLock::new();
    // SAFETY: `GetCurrentProcessId` has no preconditions.
    let own = unsafe { GetCurrentProcessId() };
    pid != own
        && process_is_elevated(pid)
        && !*SELF_ELEVATED.get_or_init(|| process_is_elevated(own))
}

pub(super) fn window_traits(hwnd: HWND, shell: HWND) -> WindowTraits {
    let style = ex_style(hwnd);
    // SAFETY: `GetWindow` and `IsWindowVisible` accept any handle value.
    let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid());
    // SAFETY: `GetWindowLongPtrW` accepts any handle value.
    let window_style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
    WindowTraits {
        visible: window_is_visible(hwnd),
        cloaked: is_cloaked(hwnd),
        tool_window: style & WS_EX_TOOLWINDOW.0 != 0,
        app_window: style & WS_EX_APPWINDOW.0 != 0,
        no_activate: style & WS_EX_NOACTIVATE.0 != 0,
        owned,
        popup: window_style & WS_POPUP.0 != 0,
        outranks_us: process_outranks_us(process_id_of(hwnd)),
        shell: hwnd == shell,
        title: title_of(hwnd),
    }
}

/// What is known of the window's title, by documented API only. Another process:
/// `GetWindowTextLengthW` reads the text directly, no message. Own process: it would send
/// `WM_GETTEXTLENGTH` to a window of our UI thread, which may be waiting on the hook thread, so
/// send it ourselves with a short timeout; a window that does not answer in time has an unknown
/// title (not an empty one), which the caller asks about again later.
/// <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendmessagetimeoutw>
pub(super) fn title_of(hwnd: HWND) -> TitleKnowledge {
    let title = |len: usize| {
        if len > 0 {
            TitleKnowledge::Present
        } else {
            TitleKnowledge::Absent
        }
    };
    // SAFETY: `GetCurrentProcessId` takes no arguments.
    if process_id_of(hwnd) != unsafe { GetCurrentProcessId() } {
        // SAFETY: `GetWindowTextLengthW` accepts any handle value.
        return title(usize::try_from(unsafe { GetWindowTextLengthW(hwnd) }).unwrap_or(0));
    }
    // SAFETY: the message carries no pointers.
    unsafe { send_bounded(hwnd, WM_GETTEXTLENGTH, LPARAM(0)) }
        .map_or(TitleKnowledge::Unknown, title)
}

pub(super) fn top_level_windows() -> windows::core::Result<Vec<HWND>> {
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        // SAFETY: `lparam` is the `&mut Vec<HWND>` passed below, alive for the whole `EnumWindows`
        // call, which runs this callback synchronously on the same thread.
        let windows = unsafe { &mut *(lparam.0 as *mut Vec<HWND>) };
        windows.push(hwnd);
        BOOL(1)
    }
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: `collect` matches `WNDENUMPROC` and only touches the Vec behind `lparam`, which
    // outlives the call.
    unsafe { EnumWindows(Some(collect), LPARAM((&raw mut windows) as isize)) }?;
    Ok(windows)
}

#[cfg(test)]
mod tests {
    use super::desktop_guid;
    use crate::types::DesktopGuid;
    use windows::core::GUID;

    #[test]
    fn desktop_guid_keeps_the_textual_layout() {
        // data1/data2/data3 big-endian, data4 verbatim: 01234567-89ab-cdef-0123-456789abcdef.
        let guid = GUID {
            data1: 0x0123_4567,
            data2: 0x89ab,
            data3: 0xcdef,
            data4: [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef],
        };
        let bytes = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
            0xcd, 0xef,
        ];
        let desktop = desktop_guid(guid).unwrap();
        assert_eq!(desktop, DesktopGuid(bytes));
        assert_eq!(desktop.to_string(), "01234567-89ab-cdef-0123-456789abcdef");
    }

    #[test]
    fn zeroed_guid_means_no_desktop() {
        assert_eq!(desktop_guid(GUID::zeroed()), None);
    }
}

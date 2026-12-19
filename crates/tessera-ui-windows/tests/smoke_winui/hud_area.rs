// SPDX-License-Identifier: GPL-3.0-or-later
//! The work area the composition root hands to `HudSurface::place_within`: the HUD picks no
//! screen of its own, so a test that shows a card says where first.

use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_settings::HUD_DURATION_MS_MAX;
use tessera_ui_platform_windows::util::to_logical;
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::LPARAM;
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows::core::BOOL;

/// The work area of the primary monitor in the logical units of the shared desktop, whose
/// origin is the primary monitor's top-left: its physical edges taken to 96-dpi lengths.
pub fn primary_work_area() -> Rect {
    // SAFETY: takes no pointer input beyond the by-value point.
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: `info` is a valid out-pointer with `cbSize` set.
    unsafe { GetMonitorInfoW(monitor, &raw mut info) }
        .ok()
        .expect("the primary monitor has info");
    let (mut dpi, mut unused) = (0, 0);
    // SAFETY: both are valid out-pointers.
    unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut dpi, &raw mut unused) }
        .expect("the primary monitor has a dpi");
    let logical = |device: i32| i64::from(to_logical(u32::try_from(device).unwrap_or(0), dpi));
    let (monitor, work) = (info.rcMonitor, info.rcWork);
    Rect::new(
        i32::try_from(logical(work.left - monitor.left)).expect("fits"),
        i32::try_from(logical(work.top - monitor.top)).expect("fits"),
        logical(work.right - work.left)
            .try_into()
            .expect("a positive width"),
        logical(work.bottom - work.top)
            .try_into()
            .expect("a positive height"),
    )
    .expect("a non-empty work area")
}

/// How long a test card stays up: the longest the preference allows.
pub const HUD_DURATION: Duration = Duration::from_millis(HUD_DURATION_MS_MAX as u64);

/// The HUD card windows of this process: visible overlays that never take the focus.
pub fn hud_windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the `&mut Vec<HWND>` of `hud_windows`, alive for the enumeration;
        // `window` is a handle `EnumWindows` just reported.
        unsafe {
            let mut process = 0u32;
            GetWindowThreadProcessId(window, Some(&raw mut process));
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32;
            let overlay =
                WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0 | WS_EX_TRANSPARENT.0;
            if process == GetCurrentProcessId()
                && style & overlay == overlay
                && IsWindowVisible(window).as_bool()
            {
                (*(list.0 as *mut Vec<HWND>)).push(window);
            }
        }
        true.into()
    }
    let mut found = Vec::new();
    // SAFETY: `collect` only pushes into `found`, which outlives the enumeration.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut found as isize)) };
    found
}

/// The card window of the running test: the card comes up on the shell's own thread, so this
/// waits for it.
pub fn find_hud() -> HWND {
    wait_for_hud(true).expect("the HUD window exists")
}

/// Waits until a card window exists (`up`) or none does (`!up`); the window then, if any.
pub fn wait_for_hud(up: bool) -> Option<HWND> {
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let mut dumped = false;
    loop {
        if up
            && !dumped
            && deadline.saturating_duration_since(std::time::Instant::now())
                < Duration::from_secs(17)
        {
            dumped = true;
            dump_windows();
        }
        let found = hud_windows().into_iter().next();
        if found.is_some() == up {
            return found;
        }
        if std::time::Instant::now() >= deadline {
            dump_windows();
            return found.filter(|_| up);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Prints every top-level window of this process: what a missing card window looked like.
fn dump_windows() {
    unsafe extern "system" fn print(window: HWND, _: LPARAM) -> BOOL {
        use windows::Win32::UI::WindowsAndMessaging::{
            GetClassNameW, GetWindowRect, GetWindowTextW,
        };
        // SAFETY: `window` is a handle `EnumWindows` just reported; the buffers are local.
        unsafe {
            let mut process = 0u32;
            GetWindowThreadProcessId(window, Some(&raw mut process));
            if process == GetCurrentProcessId() {
                let (mut class, mut title) = ([0u16; 64], [0u16; 64]);
                let class_len = GetClassNameW(window, &mut class).max(0) as usize;
                let title_len = GetWindowTextW(window, &mut title).max(0) as usize;
                let mut rect = windows::Win32::Foundation::RECT::default();
                let _ = GetWindowRect(window, &raw mut rect);
                eprintln!(
                    "PROBE window {:?} class={:?} title={:?} ex={:#x} visible={} rect=({},{},{},{})",
                    window.0,
                    String::from_utf16_lossy(&class[..class_len]),
                    String::from_utf16_lossy(&title[..title_len]),
                    GetWindowLongPtrW(window, GWL_EXSTYLE),
                    IsWindowVisible(window).as_bool(),
                    rect.left,
                    rect.top,
                    rect.right,
                    rect.bottom
                );
            }
        }
        true.into()
    }
    // SAFETY: `print` reads only.
    let _ = unsafe { EnumWindows(Some(print), LPARAM(0)) };
    eprintln!(
        "PROBE run failures {:?}",
        tessera_ui_platform_windows::shell::take_failures()
    );
}

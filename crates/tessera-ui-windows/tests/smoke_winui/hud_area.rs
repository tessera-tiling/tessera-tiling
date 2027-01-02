// SPDX-License-Identifier: GPL-3.0-or-later
//! Finds the HUD card windows of this process, and says how long a test card stays up.

use std::time::Duration;

use tessera_settings::HUD_DURATION_MS_MAX;
use windows::Win32::Foundation::HWND;
use windows::Win32::Foundation::LPARAM;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowThreadProcessId, IsWindowVisible,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows::core::BOOL;

/// How long a test card stays up: the longest the preference allows.
pub const HUD_DURATION: Duration = Duration::from_millis(HUD_DURATION_MS_MAX as u64);

/// Whether `window` is the badge of a card: its title is one invisible mark.
fn is_badge(window: HWND) -> bool {
    let mut title = [0u16; 3];
    // SAFETY: a plain query into a buffer that outlives the call.
    let length = unsafe {
        windows::Win32::UI::WindowsAndMessaging::InternalGetWindowText(window, &mut title)
    };
    length == 1 && title[0] == 0x2060
}

/// The visible top-level windows of this process.
fn own_windows() -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the `&mut Vec<HWND>` of `own_windows`, alive for the enumeration;
        // `window` is a handle `EnumWindows` just reported.
        unsafe {
            let mut process = 0u32;
            GetWindowThreadProcessId(window, Some(&raw mut process));
            if process == GetCurrentProcessId() && IsWindowVisible(window).as_bool() {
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

/// The HUD card windows of this process: visible overlays that never take the focus.
pub fn hud_windows() -> Vec<HWND> {
    let overlay = WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0 | WS_EX_TRANSPARENT.0;
    let mut found = own_windows();
    found.retain(|&window| {
        // SAFETY: a query about a window of this process.
        let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;
        style & overlay == overlay && !is_badge(window)
    });
    found
}

/// The visible window of this process with the title `name`, the whole spoken text of its card.
/// A card with a button takes the pointer, so [`hud_windows`] never lists it.
pub fn card_named(name: &str) -> Option<HWND> {
    let name: Vec<u16> = name.encode_utf16().collect();
    own_windows().into_iter().find(|&window| {
        // One unit more than the name and its end: a longer title is never cut to an equal one.
        let mut title = vec![0u16; name.len() + 2];
        // SAFETY: the window is of this process and the buffer is writable.
        let length = unsafe {
            windows::Win32::UI::WindowsAndMessaging::InternalGetWindowText(window, &mut title)
        };
        usize::try_from(length).is_ok_and(|length| title[..length] == name[..])
    })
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

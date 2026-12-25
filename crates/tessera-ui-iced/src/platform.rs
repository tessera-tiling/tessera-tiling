// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-OS dress for the HUD window once iced has opened it: click-through and
//! no focus stealing, matching the Qt provider's HUD. The window is found by
//! its "Tessera HUD" title; the platform gives iced no handle to pass around.
//! shortcut: title search instead of a native handle from winit, rename the
//! window and dress breaks, get the handle from winit when a provider can.

/// Dresses the "Tessera HUD" windows after they open; `false` when none was found yet and the
/// dress must be tried again.
pub(crate) fn dress_hud_window(interactive: bool) -> bool {
    dress(interactive)
}

#[cfg(target_os = "macos")]
fn dress(interactive: bool) -> bool {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWindowCollectionBehavior};

    let Some(mtm) = MainThreadMarker::new() else {
        return true;
    };
    let app = NSApplication::sharedApplication(mtm);
    for window in app.windows().iter() {
        let titled = window.title().to_string() == "Tessera HUD";
        if !titled {
            continue;
        }
        window.setIgnoresMouseEvents(!interactive);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        // Above the other windows without becoming the key one.
        window.orderFrontRegardless();
    }
    // winit starts the application as a regular, active one: the card then owns the focus. An
    // accessory application has no menu bar or Dock tile, and giving up the activation hands the
    // keyboard back to the application the user was in.
    // shortcut: the process hosts only the HUD today; a window that must take focus needs a
    // regular policy again.
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.deactivate();
    true
}

#[cfg(target_os = "windows")]
fn dress(interactive: bool) -> bool {
    let cards = hud_windows();
    // The first one is the uppermost: raised last, it stays above the others.
    for &card in cards.iter().rev() {
        dress_card(card, interactive);
    }
    !cards.is_empty()
}

/// The HUD windows of this process, the uppermost first.
#[cfg(target_os = "windows")]
fn hud_windows() -> Vec<windows::Win32::Foundation::HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    use windows::core::{PCWSTR, w};

    let mut found = Vec::new();
    // SAFETY: the title is a static NUL-terminated string, and the window to go on from is one
    // the same call returned.
    while let Ok(next) = unsafe {
        FindWindowExW(
            None,
            found.last().copied(),
            PCWSTR::null(),
            w!("Tessera HUD"),
        )
    } {
        // The order of the windows can change during the walk.
        if found.contains(&next) {
            break;
        }
        found.push(next);
    }
    found.retain(|&window| {
        let mut process = 0;
        // SAFETY: `process` is a live, aligned 32-bit slot; a closed window leaves it at 0.
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        process == std::process::id()
    });
    found
}

#[cfg(target_os = "windows")]
fn dress_card(hwnd: windows::Win32::Foundation::HWND, interactive: bool) {
    tessera_ui_platform_windows::hud::focus_guard::keep_inactive_under_pointer(hwnd);
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, HWND_TOPMOST, SW_HIDE, SW_SHOWNOACTIVATE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos,
        ShowWindow, WS_CAPTION, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
        WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_THICKFRAME, WS_VISIBLE,
    };

    let frame = WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
    // SAFETY: `hwnd` is a window of this process; style bits and placement flags are plain
    // integers, and a window that closed meanwhile only makes the calls fail.
    unsafe {
        let old = (
            GetWindowLongPtrW(hwnd, GWL_STYLE) as u32,
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32,
        );
        let style = (old.0 & !(frame | WS_VISIBLE.0)) | WS_POPUP.0;
        let mut ex_style = old.1 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0;
        if interactive {
            ex_style &= !WS_EX_TRANSPARENT.0;
        } else {
            ex_style |= WS_EX_TRANSPARENT.0;
        }
        // The window opens hidden and framed. Make it a bare popup and show it without
        // activation, so the foreground stays with the window the user is in. A window is hidden
        // while its frame changes; a card that is dressed already does not blink.
        if old != (style | WS_VISIBLE.0, ex_style) {
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);
        }
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

#[cfg(all(target_os = "linux", not(target_os = "windows")))]
fn dress(interactive: bool) -> bool {
    use x11rb::connection::Connection as _;
    use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
    use x11rb::protocol::xproto::ClipOrdering;

    let Ok((conn, screen)) = x11rb::connect(None) else {
        return false;
    };
    let root = conn.setup().roots[screen].root;
    let Some(hud) = find_hud(&conn, root) else {
        return false;
    };
    if interactive {
        let _ = conn.shape_mask(SO::SET, SK::INPUT, hud, 0, 0, x11rb::NONE);
    } else {
        // Empty input shape: every click falls through to the windows below.
        let _ = conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, hud, 0, 0, &[]);
    }
    // The dress counts once the server reads the shape back. The server also drops what a
    // connection asked for when it closes without waiting for an answer.
    conn.shape_get_rectangles(hud, SK::INPUT)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .is_some_and(|reply| reply.rectangles.is_empty() != interactive)
}

#[cfg(all(target_os = "linux", not(target_os = "windows")))]
fn find_hud(conn: &x11rb::rust_connection::RustConnection, root: u32) -> Option<u32> {
    use x11rb::protocol::xproto::{ConnectionExt as _, Window};

    let atom = |name: &[u8]| {
        conn.intern_atom(false, name)
            .ok()
            .and_then(|reply| reply.reply().ok().map(|r| r.atom))
    };
    let (Some(net_name), Some(utf8)) = (atom(b"_NET_WM_NAME"), atom(b"UTF8_STRING")) else {
        return None;
    };
    // `_NET_WM_NAME` is `UTF8_STRING`: asking for another type returns no value at all.
    let titled = |window: Window| -> bool {
        conn.get_property(false, window, net_name, utf8, 0, 64)
            .ok()
            .and_then(|reply| reply.reply().ok())
            .is_some_and(|reply| reply.value == b"Tessera HUD")
    };
    let children = conn.query_tree(root).ok()?.reply().ok()?.children;
    for child in children {
        if titled(child) {
            return Some(child);
        }
        if let Some(found) = find_hud(conn, child) {
            return Some(found);
        }
    }
    None
}

#[cfg(target_os = "linux")]
pub(crate) use tessera_ui_platform_freedesktop::motion::watch_reduced_motion;

#[cfg(target_os = "linux")]
pub(crate) use tessera_ui_platform_freedesktop::prefers_high_contrast;

#[cfg(target_os = "macos")]
pub(crate) fn prefers_high_contrast() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
}

#[cfg(target_os = "windows")]
pub(crate) fn prefers_high_contrast() -> bool {
    use tessera_ui::EnvironmentAppearance;
    tessera_ui_platform_windows::WindowsEnvironmentAppearance::default().prefers_high_contrast()
}

#[cfg(target_os = "macos")]
pub(crate) fn reduced_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(target_os = "windows")]
pub(crate) fn reduced_motion() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled = 1i32;
    // SAFETY: this query writes one BOOL to the supplied live, aligned 32-bit slot.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            Default::default(),
        )
    };
    result.is_ok() && enabled == 0
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GWL_EXSTYLE, GWL_STYLE, GetForegroundWindow,
        GetWindowLongPtrW, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
    };
    use windows::core::w;

    /// The card of a window session and an ordinary card can open in the same turn, and one dress
    /// serves both.
    #[test]
    fn one_dress_shows_every_card_without_the_focus() {
        // SAFETY: the class is one of the system, the texts are static, and the windows belong to
        // this thread until they are destroyed below.
        let cards: [HWND; 2] = std::array::from_fn(|_| unsafe {
            CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("Tessera HUD"),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                40,
                40,
                None,
                None,
                None,
                None,
            )
            .expect("a hidden window")
        });
        let dressed = dress_hud_window(false);
        // SAFETY: both windows are alive; the calls only read.
        let seen = cards.map(|card| unsafe {
            (
                // Not `IsWindowVisible`: it is false for every window of a session without a
                // visible desktop, such as the one of a login over SSH.
                GetWindowLongPtrW(card, GWL_STYLE) as u32 & WS_VISIBLE.0 != 0,
                GetWindowLongPtrW(card, GWL_EXSTYLE) as u32,
                GetForegroundWindow() == card,
            )
        });
        for card in cards {
            // SAFETY: this thread made the window.
            unsafe { DestroyWindow(card) }.expect("the window closes");
        }
        assert!(dressed);
        for (visible, ex_style, in_front) in seen {
            assert!(visible, "each card shows");
            assert!(!in_front, "no card takes the focus");
            let quiet = WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0;
            assert_eq!(ex_style & quiet, quiet, "each card is dressed");
        }
    }
}

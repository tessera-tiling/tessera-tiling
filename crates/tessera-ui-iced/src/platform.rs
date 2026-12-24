// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-OS dress for the HUD window once iced has opened it: click-through and
//! no focus stealing, matching the Qt provider's HUD. The window is found by
//! its "Tessera HUD" title; the platform gives iced no handle to pass around.
//! shortcut: title search instead of a native handle from winit, rename the
//! window and dress breaks, get the handle from winit when a provider can.

/// Dresses the newest "Tessera HUD" window after it opens; `false` when the window was not
/// found yet and the dress must be tried again.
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
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GWL_EXSTYLE, GWL_STYLE, GetWindowLongPtrW, HWND_TOPMOST, SW_HIDE,
        SW_SHOWNOACTIVATE, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SetWindowLongPtrW, SetWindowPos, ShowWindow, WS_CAPTION, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
        WS_THICKFRAME,
    };
    use windows::core::PCWSTR;

    let title: Vec<u16> = "Tessera HUD\0".encode_utf16().collect();
    // SAFETY: `title` is valid NUL-terminated UTF-16 and no other pointer is passed.
    let Ok(hwnd) = (unsafe { FindWindowW(None, PCWSTR(title.as_ptr())) }) else {
        return false;
    };
    // SAFETY: `hwnd` is the window `FindWindowW` just returned, checked non-null above.
    let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as usize
        & !(WS_EX_TRANSPARENT.0 as usize)
        | if interactive {
            0
        } else {
            WS_EX_TRANSPARENT.0 as usize
        }
        | WS_EX_NOACTIVATE.0 as usize
        | WS_EX_TOOLWINDOW.0 as usize;
    // SAFETY: same `hwnd` as above; style bits and placement flags are plain integers.
    unsafe {
        // The window opens hidden and framed. Make it a bare popup and show it without
        // activation, so the foreground stays with the window the user is in. A window dressed
        // again is hidden while its frame changes.
        let _ = ShowWindow(hwnd, SW_HIDE);
        let frame =
            WS_CAPTION.0 | WS_THICKFRAME.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;
        let style = (GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & !frame) | WS_POPUP.0;
        let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
        let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);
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
    true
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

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

/// Whether [`pass_room`] holds until the window changes. X11 keeps an input shape for each window;
/// macOS and Windows let a whole window through or none of it, so there it follows the pointer.
pub(crate) const ROOM_HOLDS: bool = cfg!(target_os = "linux");

/// Whether a window here can have a see-through part: an X11 session needs a compositor for it.
#[cfg(not(target_os = "linux"))]
pub(crate) const fn clear_window() -> bool {
    true
}

/// Whether a window here can have a see-through part: an X11 session needs a compositor for it.
#[cfg(target_os = "linux")]
pub(crate) fn clear_window() -> bool {
    use x11rb::protocol::xproto::ConnectionExt as _;

    let Ok((conn, screen)) = x11rb::connect(None) else {
        return true;
    };
    let owner = || {
        let name = format!("_NET_WM_CM_S{screen}");
        let atom = conn
            .intern_atom(false, name.as_bytes())
            .ok()?
            .reply()
            .ok()?;
        let reply = conn.get_selection_owner(atom.atom).ok()?.reply().ok()?;
        Some(reply.owner != x11rb::NONE)
    };
    owner().unwrap_or(true)
}

/// Lets a click in the clear `room` of `window` reach the window below; a click inside it still
/// reaches `window`. `room` is in logical units, of which one has `scale` pixels.
#[cfg(target_os = "linux")]
pub(crate) fn pass_room(window: &dyn iced::window::Window, room: iced::Padding, scale: f32) {
    use iced::window::raw_window_handle::RawWindowHandle;
    use x11rb::connection::Connection as _;
    use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
    use x11rb::protocol::xproto::{ClipOrdering, ConnectionExt as _, Rectangle};

    let id = match window.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Xlib(handle)) => handle.window as u32,
        Ok(RawWindowHandle::Xcb(handle)) => handle.window.get(),
        _ => return,
    };
    let Ok((conn, _)) = x11rb::connect(None) else {
        return;
    };
    let size = conn.get_geometry(id).ok().and_then(|c| c.reply().ok());
    let Some(size) = size else {
        return;
    };
    let px = |side: f32| (side * scale).round() as u16;
    let inside = Rectangle {
        x: px(room.left) as i16,
        y: px(room.top) as i16,
        width: size.width.saturating_sub(px(room.x())),
        height: size.height.saturating_sub(px(room.y())),
    };
    let ordering = ClipOrdering::UNSORTED;
    let _ = conn.shape_rectangles(SO::SET, SK::INPUT, ordering, id, 0, 0, &[inside]);
    let _ = conn.flush();
    // The server drops what a connection asked for when it closes without waiting for an answer.
    let _ = conn
        .shape_get_rectangles(id, SK::INPUT)
        .map(|cookie| cookie.reply());
}

/// Lets a click in the clear `room` of `window` reach the window below while the pointer is there.
#[cfg(target_os = "macos")]
pub(crate) fn pass_room(window: &dyn iced::window::Window, room: iced::Padding, _scale: f32) {
    use iced::window::raw_window_handle::RawWindowHandle;
    use objc2_app_kit::{NSEvent, NSView};

    let Ok(RawWindowHandle::AppKit(handle)) = window.window_handle().map(|h| h.as_raw()) else {
        return;
    };
    // SAFETY: the handle names the content view of a live window, borrowed for this call only,
    // which the event loop makes on the main thread.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    let Some(window) = view.window() else {
        return;
    };
    // Both are in points of the screen, whose y grows upwards.
    let (frame, at) = (window.frame(), NSEvent::mouseLocation());
    let passes = in_room(
        (
            at.x - frame.origin.x,
            frame.origin.y + frame.size.height - at.y,
        ),
        (frame.size.width, frame.size.height),
        room,
        1.0,
    );
    if window.ignoresMouseEvents() != passes {
        window.setIgnoresMouseEvents(passes);
    }
}

/// Lets a click in the clear `room` of `window` reach the window below while the pointer is there.
#[cfg(target_os = "windows")]
pub(crate) fn pass_room(window: &dyn iced::window::Window, room: iced::Padding, scale: f32) {
    use iced::window::raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::{HWND, POINT, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetCursorPos, GetWindowLongPtrW, GetWindowRect, SetWindowLongPtrW,
        WS_EX_TRANSPARENT,
    };

    let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|h| h.as_raw()) else {
        return;
    };
    let hwnd = HWND(handle.hwnd.get() as *mut _);
    let (mut frame, mut at) = (RECT::default(), POINT::default());
    // SAFETY: the handle names a live window of this process, both slots are live, and the style
    // bits are plain integers.
    unsafe {
        if GetWindowRect(hwnd, &mut frame).is_err() || GetCursorPos(&mut at).is_err() {
            return;
        }
        let passes = in_room(
            (f64::from(at.x - frame.left), f64::from(at.y - frame.top)),
            (
                f64::from(frame.right - frame.left),
                f64::from(frame.bottom - frame.top),
            ),
            room,
            scale,
        );
        let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let through = WS_EX_TRANSPARENT.0 as isize;
        let new = if passes {
            old | through
        } else {
            old & !through
        };
        if new != old {
            let _ = SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
        }
    }
}

/// Whether the point `at` lies in the clear `room` of a window of `size`, outside what it shows.
/// Both are in pixels from the top left corner.
#[cfg(not(target_os = "linux"))]
fn in_room(at: (f64, f64), size: (f64, f64), room: iced::Padding, scale: f32) -> bool {
    let within = |room: iced::Padding| {
        let px = |side: f32| f64::from(side * scale);
        (px(room.left)..size.0 - px(room.right)).contains(&at.0)
            && (px(room.top)..size.1 - px(room.bottom)).contains(&at.1)
    };
    within(iced::Padding::ZERO) && !within(room)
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
        // Whether clicks pass changes with the pointer and does not touch the frame.
        let passes = WS_EX_TRANSPARENT.0;
        if (old.0, old.1 | passes) != (style | WS_VISIBLE.0, ex_style | passes) {
            let _ = ShowWindow(hwnd, SW_HIDE);
            let _ = SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
        }
        if old.1 != ex_style {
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

#[cfg(all(test, not(target_os = "linux")))]
mod room_tests {
    /// A click passes in the clear room alone, not on the card or beside the window.
    #[test]
    fn only_the_clear_room_lets_a_click_pass() {
        let room = iced::Padding {
            top: 26.0,
            right: 40.0,
            bottom: 54.0,
            left: 40.0,
        };
        for scale in [1.0_f32, 1.5, 2.0] {
            let px = |side: f64| side * f64::from(scale);
            let passes = |x, y| super::in_room((px(x), px(y)), (px(380.0), px(180.0)), room, scale);
            for (x, y) in [(40.0, 26.0), (339.0, 125.0), (-1.0, 60.0), (60.0, 180.0)] {
                assert!(!passes(x, y), "{x},{y} at {scale}");
            }
            for (x, y) in [(39.0, 60.0), (60.0, 25.0), (340.0, 60.0), (60.0, 126.0)] {
                assert!(passes(x, y), "{x},{y} at {scale}");
            }
        }
    }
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

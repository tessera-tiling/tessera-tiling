// SPDX-License-Identifier: GPL-3.0-or-later
//! The native window of the card: how it is found, how opaque it is composed and which clicks it
//! takes.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::LPARAM;
use windows::core::BOOL;

static SHOWN_TO_READERS: AtomicBool = AtomicBool::new(false);

/// Lets UI Automation read the badges that this process shows from now on: a test reads their
/// place there. The application hides them.
pub fn show_badges_to_readers() {
    SHOWN_TO_READERS.store(true, Ordering::Relaxed);
}

/// Composes the shown card window titled `title` at `opacity` (`0.0..=1.0`) through its layered
/// alpha. Nothing happens while no such window is on screen.
pub(super) fn set_opacity(title: &str, opacity: f64) {
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, LWA_ALPHA, SetLayeredWindowAttributes, SetWindowLongPtrW,
        WS_EX_LAYERED,
    };
    let Some(hwnd) = card_window(title) else {
        return;
    };
    let alpha = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
    // SAFETY: `hwnd` is this process's card window; the style and alpha calls only change how
    // the desktop composes it.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if style & WS_EX_LAYERED.0 as isize == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        }
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
    }
}

/// WinUI's clear backdrop exposes the desktop to the eye, but the layered HWND still owns its
/// rectangular input area. Give interactive cards the core's shape; the separate shadow is inert.
pub(super) fn shape_card(hwnd: windows::Win32::Foundation::HWND, radius: Option<u32>) {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    // SAFETY: the shell thread owns `hwnd`; ownership of a region transfers only on success.
    unsafe {
        let Some(radius) = radius else {
            SetWindowRgn(hwnd, None, true);
            return;
        };
        let mut bounds = RECT::default();
        if GetWindowRect(hwnd, &raw mut bounds).is_err() {
            return;
        }
        let diameter = crate::util::scale_dpi(2 * radius, GetDpiForWindow(hwnd));
        // Keep the antialiased edge inside the integer region's one-pixel raster margin.
        let region = CreateRoundRectRgn(
            -1,
            -1,
            bounds.right - bounds.left + 1,
            bounds.bottom - bounds.top + 1,
            diameter,
            diameter,
        );
        if !region.is_invalid() && SetWindowRgn(hwnd, Some(region), true) == 0 {
            let _ = DeleteObject(region.into());
        }
    }
}

/// Whether the whole title of `hwnd` is `title`.
fn has_title(hwnd: windows::Win32::Foundation::HWND, title: &[u16]) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::InternalGetWindowText;
    // The closing zero, and one unit more: a longer title is not cut to an equal one.
    let mut text = vec![0u16; title.len() + 2];
    // Read without a message: `GetWindowTextW` waits on the thread of a window of this
    // process, which may itself be waiting on this one.
    // SAFETY: a plain query into a buffer that outlives the call.
    let len = unsafe { InternalGetWindowText(hwnd, &mut text) }.max(0) as usize;
    text[..len] == *title
}

/// The visible window of this process titled `title`: the card on screen.
pub(super) fn card_window(title: &str) -> Option<windows::Win32::Foundation::HWND> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
    };
    struct Search {
        title: Vec<u16>,
        found: Option<HWND>,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        // SAFETY: `param` carries the `Search` of `card_window`, alive through the call.
        let search = unsafe { &mut *(param.0 as *mut Search) };
        // SAFETY: plain queries about the window being enumerated.
        let matches = unsafe {
            let mut process = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&raw mut process));
            process == GetCurrentProcessId()
                && has_title(hwnd, &search.title)
                && IsWindowVisible(hwnd).as_bool()
        };
        if matches {
            search.found = Some(hwnd);
            false.into()
        } else {
            true.into()
        }
    }
    if title.is_empty() {
        return None;
    }
    let mut search = Search {
        title: title.encode_utf16().collect(),
        found: None,
    };
    // SAFETY: `visit` only touches the `Search` behind `lparam`, which outlives the enumeration.
    unsafe {
        let _ = EnumWindows(Some(visit), LPARAM((&raw mut search) as isize));
    }
    search.found
}

/// Makes the window titled `title` take no click, no focus and no place in the task switcher,
/// and puts it above the card. False while no such window is on screen.
pub(super) fn pass_through(title: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetWindowLongPtrW, HWND_NOTOPMOST, HWND_TOPMOST, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos, WS_EX_TOOLWINDOW,
    };
    let Some(hwnd) = card_window(title) else {
        return false;
    };
    // SAFETY: `hwnd` is this process's badge window; only its composition changes.
    unsafe {
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) | WS_EX_TOOLWINDOW.0 as isize;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, card_style(style, false));
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED;
        for place in [HWND_NOTOPMOST, HWND_TOPMOST] {
            let _ = SetWindowPos(hwnd, Some(place), 0, 0, 0, 0, flags);
        }
    }
    if !SHOWN_TO_READERS.load(Ordering::Relaxed)
        && let Err(error) = hide_from_readers(hwnd)
    {
        tracing::warn!(%error, "a screen reader finds the window of the badge");
    }
    true
}

unsafe extern "system" fn answer_no_reader(
    hwnd: windows::Win32::Foundation::HWND,
    message: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{DefWindowProcW, WM_GETOBJECT};
    // SAFETY: passes the arguments of the system on.
    unsafe {
        if message == WM_GETOBJECT {
            DefWindowProcW(hwnd, message, wparam, lparam)
        } else {
            DefSubclassProc(hwnd, message, wparam, lparam)
        }
    }
}

/// Takes `hwnd` and the windows in it out of the views a screen reader walks: the card names who
/// speaks, so its badge has nothing to add.
fn hide_from_readers(hwnd: windows::Win32::Foundation::HWND) -> windows::core::Result<()> {
    use windows::Win32::Foundation::{HWND, VARIANT_FALSE};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    use windows::Win32::System::Variant::{VARIANT, VT_BOOL};
    use windows::Win32::UI::Accessibility::{
        CAccPropServices, IAccPropServices, IsContentElement_Property_GUID,
        IsControlElement_Property_GUID,
    };
    use windows::Win32::UI::Shell::SetWindowSubclass;
    use windows::Win32::UI::WindowsAndMessaging::{
        CHILDID_SELF, EnumChildWindows, OBJID_CLIENT, OBJID_WINDOW,
    };
    unsafe extern "system" fn collect(child: HWND, list: LPARAM) -> BOOL {
        // SAFETY: `list` is the `Vec<HWND>` below, alive for the enumeration.
        unsafe { (*(list.0 as *mut Vec<HWND>)).push(child) };
        true.into()
    }
    let mut windows = vec![hwnd];
    // SAFETY: `collect` only pushes into `windows`.
    let _ =
        unsafe { EnumChildWindows(Some(hwnd), Some(collect), LPARAM(&raw mut windows as isize)) };
    // WinUI answers UI Automation for the window that holds its content, past any annotation.
    // Without that answer Windows describes the window itself, which the annotation hides.
    for child in &windows[1..] {
        // SAFETY: the window belongs to this thread; the procedure keeps no data.
        unsafe { SetWindowSubclass(*child, Some(answer_no_reader), 1, 0) }.ok()?;
    }
    let mut no = VARIANT::default();
    // SAFETY: the empty variant becomes a plain VT_BOOL.
    unsafe {
        let fields = &mut *no.Anonymous.Anonymous;
        fields.vt = VT_BOOL;
        fields.Anonymous.boolVal = VARIANT_FALSE;
    }
    // SAFETY: COM runs on the window thread, and the windows belong to it.
    unsafe {
        let services: IAccPropServices =
            CoCreateInstance(&CAccPropServices, None, CLSCTX_INPROC_SERVER)?;
        for window in windows {
            for object in [OBJID_WINDOW, OBJID_CLIENT] {
                for view in [
                    IsControlElement_Property_GUID,
                    IsContentElement_Property_GUID,
                ] {
                    services.SetHwndProp(window, object.0 as u32, CHILDID_SELF, view, &no)?;
                }
            }
        }
    }
    Ok(())
}

/// Puts the window titled `title` back above the other windows of this process, if one covers it.
pub(super) fn keep_above(title: &str) {
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        GW_HWNDPREV, GetWindow, GetWindowThreadProcessId, HWND_TOPMOST, IsWindowVisible,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
    };
    let Some(hwnd) = card_window(title) else {
        return;
    };
    // SAFETY: plain queries; a window that goes meanwhile answers with an error.
    let covered = unsafe {
        std::iter::successors(GetWindow(hwnd, GW_HWNDPREV).ok(), |above| {
            GetWindow(*above, GW_HWNDPREV).ok()
        })
        .any(|above| {
            let mut process = 0u32;
            GetWindowThreadProcessId(above, Some(&raw mut process));
            process == GetCurrentProcessId() && IsWindowVisible(above).as_bool()
        })
    };
    if covered {
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: `hwnd` is this process's badge window; only its place in the stack changes.
        let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags) };
    }
}

pub(super) fn card_style(style: isize, buttons: bool) -> isize {
    use windows::Win32::UI::WindowsAndMessaging::{WS_EX_NOACTIVATE, WS_EX_TRANSPARENT};
    let style = style | WS_EX_NOACTIVATE.0 as isize;
    let mask = WS_EX_TRANSPARENT.0 as isize;
    if buttons { style & !mask } else { style | mask }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, MSG, PM_REMOVE, PeekMessageW, WINDOW_EX_STYLE,
        WS_EX_NOACTIVATE, WS_OVERLAPPED, WS_POPUP,
    };
    use windows::core::{HSTRING, w};

    #[test]
    fn a_button_only_changes_pointer_transparency() {
        use windows::Win32::UI::WindowsAndMessaging::{WS_EX_NOACTIVATE, WS_EX_TRANSPARENT};
        let passive = super::card_style(0, false);
        let active = super::card_style(passive, true);
        assert_ne!(active & WS_EX_NOACTIVATE.0 as isize, 0);
        assert_eq!(active & WS_EX_TRANSPARENT.0 as isize, 0);
        assert_eq!(passive ^ active, WS_EX_TRANSPARENT.0 as isize);
    }

    #[test]
    fn a_card_is_found_by_its_whole_name_however_long_it_is() {
        // The last unit stands past the 512 the lookup once read; the emoji takes two units.
        // The name alone: without a desktop to show it, Windows calls no window visible.
        let name = format!("{}\u{1f600}!", "a very long announcement ".repeat(40));
        // SAFETY: a plain top-level `STATIC` window owned by this thread.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                &HSTRING::from(&name),
                WS_POPUP,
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
        let units: Vec<u16> = name.encode_utf16().collect();
        let whole = super::has_title(window, &units);
        let shorter = super::has_title(window, &units[..units.len() - 1]);
        // SAFETY: the window belongs to this thread.
        let _ = unsafe { DestroyWindow(window) };
        assert!(whole);
        assert!(!shorter, "a longer title is not the name");
    }

    #[test]
    fn finding_the_card_waits_on_no_thread_of_this_process() {
        let (made, window_made) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        // A top-level window whose thread waits without pumping messages.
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
            let _ = done.send(super::card_window("card").is_some());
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

// SPDX-License-Identifier: GPL-3.0-or-later
//! Window-class registration, creation, per-window state and the message pump.

use std::ffi::c_void;

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CREATESTRUCTW, CreateWindowExW, DispatchMessageW, GWLP_USERDATA, GetMessageW,
    GetWindowLongPtrW, IDC_ARROW, LoadCursorW, MSG, RegisterClassW, SetWindowLongPtrW,
    TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_NCCREATE, WNDCLASSW, WNDPROC,
};
use windows::core::{PCWSTR, Result};

use crate::util::wide;

pub(crate) fn hinstance() -> HINSTANCE {
    // SAFETY: `GetModuleHandleW(None)` only reads the current module handle.
    unsafe { GetModuleHandleW(None) }
        .map(Into::into)
        .unwrap_or_default()
}

/// Registers `name` once per process; re-registration fails and is ignored.
pub(crate) fn register_class(name: PCWSTR, proc: WNDPROC) {
    // SAFETY: `name` is a `'static` NUL-terminated literal (`w!`), the proc is
    // an `extern "system"` function and every other field is plain data.
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: proc,
            hInstance: hinstance(),
            lpszClassName: name,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as usize as *mut c_void),
            ..Default::default()
        };
        RegisterClassW(&class);
    }
}

/// A window geometry in device pixels.
pub(crate) struct Geometry {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

/// Creates a window whose `GWLP_USERDATA` is `state`.
///
/// # Safety
/// `state` must point to a `T` that outlives the window (the owner destroys
/// the window before dropping it) and `class` must be registered.
pub(crate) unsafe fn create<T>(
    ex_style: WINDOW_EX_STYLE,
    class: PCWSTR,
    title: &str,
    style: WINDOW_STYLE,
    geometry: Geometry,
    parent: Option<HWND>,
    state: *const T,
) -> Result<HWND> {
    let title = wide(title);
    // SAFETY: `title` outlives the call; the caller guarantees `state`.
    unsafe {
        CreateWindowExW(
            ex_style,
            class,
            PCWSTR(title.as_ptr()),
            style,
            geometry.x,
            geometry.y,
            geometry.width,
            geometry.height,
            parent,
            None,
            Some(hinstance()),
            Some(state.cast::<c_void>()),
        )
    }
}

/// The state attached by [`create`], installed on `WM_NCCREATE`.
///
/// # Safety
/// Only call from the window procedure of a window made by [`create::<T>`].
pub(crate) unsafe fn state<'a, T>(hwnd: HWND, msg: u32, lparam: LPARAM) -> Option<&'a T> {
    if msg == WM_NCCREATE {
        let create = lparam.0 as *const CREATESTRUCTW;
        // SAFETY: on `WM_NCCREATE` `lparam` points to a valid `CREATESTRUCTW`.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, (*create).lpCreateParams as isize) };
    }
    // SAFETY: the slot holds either null or the `T` pointer stored above,
    // which the creator keeps alive for the window's lifetime.
    unsafe { (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const T).as_ref() }
}

/// Runs the thread's message loop until `WM_QUIT`.
pub(crate) fn pump() {
    let mut msg = MSG::default();
    // SAFETY: `msg` is a valid out-pointer; `GetMessageW` returns -1 on error,
    // which ends the loop like `WM_QUIT` (0).
    while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {
        // SAFETY: `msg` was filled by `GetMessageW`.
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

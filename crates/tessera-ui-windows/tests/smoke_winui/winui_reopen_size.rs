// SPDX-License-Identifier: GPL-3.0-or-later
//! The size and the place that the person gave the Preferences window, after a later request
//! or a change of the monitor.

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_test_support::test_support::test_env::exit_unrun;
use tessera_ui_windows::WinUiRuntimeAdapter;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, PostMessageW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetWindowPos,
    WM_CLOSE, WM_DISPLAYCHANGE, WM_EXITSIZEMOVE,
};

use crate::common::{monitor_dpi_by_handle, uia, work_area::work_area};

const WAIT: Duration = Duration::from_secs(30);
/// No event says that the window has answered a request that changes nothing.
const ANSWER: Duration = Duration::from_secs(1);

fn rect(window: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: a plain query about the live window of this test.
    unsafe { GetWindowRect(window, &raw mut rect) }.expect("the window has a rectangle");
    rect
}

fn height(rect: RECT) -> i32 {
    rect.bottom - rect.top
}

/// Gives the window a place and a height, and reads what it took.
fn place(window: HWND, left: i32, top: i32, tall: i32) -> RECT {
    let now = rect(window);
    // SAFETY: the window belongs to this test; the flags keep its stacking and the focus.
    unsafe {
        SetWindowPos(
            window,
            None,
            left,
            top,
            now.right - now.left,
            tall,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .expect("the window takes another place");
    rect(window)
}

/// The work area of a monitor of [`monitor_dpi_by_handle`], in physical pixels.
fn work_area_of(monitor: u64) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the handle comes from the enumeration of this run, and `info` has its size set.
    unsafe { GetMonitorInfoW(HMONITOR(monitor as usize as *mut _), &mut info) }
        .ok()
        .expect("monitor bounds");
    info.rcWork
}

fn adapter() -> WinUiRuntimeAdapter {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let held = model.clone();
    let adapter = WinUiRuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || held.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter
}

fn request(adapter: &WinUiRuntimeAdapter) -> HWND {
    adapter.activate_action(PREFERENCES_ACTION);
    let window = uia::wait_until(WAIT, uia::process_window).expect("the window appears");
    uia::pump_for(ANSWER);
    window
}

#[test]
#[ignore = "requires a live WinUI desktop"]
fn a_later_request_keeps_the_size_and_the_place_of_the_window() {
    let _live = uia::live_window();
    let adapter = adapter();
    let request = || request(&adapter);
    let window = request();
    let first = rect(window);
    // SAFETY: the window belongs to this test; the flags keep its stacking and the focus.
    unsafe {
        SetWindowPos(
            window,
            None,
            first.left + 24,
            first.top + 16,
            first.right - first.left,
            first.bottom - first.top - 40,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .expect("the window takes another size");
    let chosen = rect(window);
    assert_ne!(
        chosen.bottom - chosen.top,
        first.bottom - first.top,
        "the window has another height"
    );

    assert_eq!(request(), window);
    assert_eq!(rect(window), chosen, "a request for the open window");

    // SAFETY: the message of the close box, to the live window of this test.
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.expect("WM_CLOSE");
    uia::wait_until(WAIT, || uia::process_window().is_none().then_some(()))
        .expect("the close box hides the window");
    assert_eq!(request(), window);
    assert_eq!(rect(window), chosen, "a request after the close box");
}

#[test]
#[ignore = "requires a live WinUI desktop"]
fn a_change_of_the_monitor_keeps_a_window_taller_than_its_first_height() {
    let _live = uia::live_window();
    let adapter = adapter();
    let window = request(&adapter);
    let first = rect(window);
    let work = work_area();
    let chosen = place(window, first.left, work.top, work.bottom - work.top);
    if height(chosen) <= height(first) {
        exit_unrun(
            "a_change_of_the_monitor_keeps_a_window_taller_than_its_first_height",
            "a work area taller than the first height of the window",
            &format!("the work area is {work:?}"),
        )
    }
    for message in [WM_DISPLAYCHANGE, WM_EXITSIZEMOVE] {
        // SAFETY: a message without data, to the live window of this test.
        unsafe { SendMessageW(window, message, None, None) };
        uia::pump_for(ANSWER);
        assert_eq!(rect(window), chosen, "after a change of the monitor");
    }
}

#[test]
#[ignore = "requires a live WinUI desktop with two monitors of the same scale"]
fn a_move_to_another_monitor_and_back_keeps_the_height_of_the_window() {
    const TEST: &str = "a_move_to_another_monitor_and_back_keeps_the_height_of_the_window";
    const NEEDS: &str = "two monitors of the same scale with room above the first height";
    let _live = uia::live_window();
    let monitors = monitor_dpi_by_handle();
    let (home, away) = match monitors[..] {
        [home, away, ..] if home.1 == away.1 => (work_area_of(home.0), work_area_of(away.0)),
        _ => exit_unrun(TEST, NEEDS, &format!("the monitors are {monitors:?}")),
    };
    let adapter = adapter();
    let window = request(&adapter);
    let first = height(rect(window));
    let tall = height(home).min(height(away));
    if tall <= first {
        exit_unrun(
            TEST,
            NEEDS,
            &format!("{tall} px of room, {first} px at first"),
        )
    }
    place(window, home.left, home.top, tall);
    for work in [away, home] {
        place(window, work.left, work.top, height(rect(window)));
        // A drag ends with this message; the window then measures its new monitor.
        // SAFETY: a message without data, to the live window of this test.
        unsafe { SendMessageW(window, WM_EXITSIZEMOVE, None, None) };
        uia::pump_for(ANSWER);
        let now = rect(window);
        println!("on the monitor with {work:?} the window is at {now:?}");
        assert_eq!((now.left, now.top), (work.left, work.top), "the place");
        assert_eq!(height(now), tall, "the height after a move");
    }
}

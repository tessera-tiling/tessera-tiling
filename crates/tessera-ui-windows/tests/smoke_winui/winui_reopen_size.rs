// SPDX-License-Identifier: GPL-3.0-or-later
//! The size and the place that the person gave the Preferences window, after a later request.

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_windows::WinUiRuntimeAdapter;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowRect, PostMessageW, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos, WM_CLOSE,
};

use crate::common::uia;

const WAIT: Duration = Duration::from_secs(30);
/// No event says that the window has answered a request that changes nothing.
const ANSWER: Duration = Duration::from_secs(1);

fn rect(window: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: a plain query about the live window of this test.
    unsafe { GetWindowRect(window, &raw mut rect) }.expect("the window has a rectangle");
    rect
}

#[test]
#[ignore = "requires a live WinUI desktop"]
fn a_later_request_keeps_the_size_and_the_place_of_the_window() {
    let _live = uia::live_window();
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
    let request = || {
        adapter.activate_action(PREFERENCES_ACTION);
        let window = uia::wait_until(WAIT, uia::process_window).expect("the window appears");
        uia::pump_for(ANSWER);
        window
    };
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

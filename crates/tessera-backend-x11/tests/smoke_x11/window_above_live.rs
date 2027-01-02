// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! `WindowAbove::keep_window_above` on a live xfwm4: the request is asked once and the state is
//! read back without waiting (the caller may be a GTK main thread), so the manager may apply it
//! after the first read. Asking again is how a caller learns the outcome: it must reach
//! `Applied` once the window lists ABOVE, and a window the manager does not manage is
//! `WindowGone`, never a success.

use crate::common;

use common::live_window::LiveWindow;
use common::wait_for;
use tessera_backend::{BackendError, OperationResult, WindowId};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_keep_window_above_reports_applied_once_the_manager_applied_it() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let above = session.window_above().expect("window above facet");

    let fixture = LiveWindow::builder(b"tessera-above-live")
        .at(100, 100)
        .size(320, 240)
        .min_size(200, 150)
        .map();
    let window = fixture.id();
    common::wait_for_window_in_snapshot(session.driver(), window);

    let mut last = None;
    assert!(
        wait_for(common::DEADLINE, || {
            last = above.keep_window_above(window).ok();
            matches!(last, Some(OperationResult::Applied { .. }))
        }),
        "keep_window_above never reported Applied, last {last:?}"
    );

    let state = fixture
        .connection
        .intern_atom(false, b"_NET_WM_STATE")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let above_atom = fixture
        .connection
        .intern_atom(false, b"_NET_WM_STATE_ABOVE")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let wire: Vec<u32> = fixture
        .connection
        .get_property(false, fixture.window, state, AtomEnum::ATOM, 0, 64)
        .unwrap()
        .reply()
        .unwrap()
        .value32()
        .map(Iterator::collect)
        .unwrap_or_default();
    assert!(wire.contains(&above_atom), "_NET_WM_STATE lacks ABOVE");
    let user = LiveWindow::builder(b"tessera-above-focus-owner")
        .at(450, 100)
        .map();
    common::wait_for_window_in_snapshot(session.driver(), user.id());
    let request = session
        .driver()
        .window_focus_request()
        .expect("focus request");
    let read = session.driver().window_focus_read().expect("focus read");
    let focus = || {
        let input = user.connection.get_input_focus().unwrap().reply().unwrap();
        (read.focused().expect("active window"), input.focus)
    };
    let expected = (Some(user.id()), user.window);
    let _ = request.focus(user.id()).expect("focus the user's window");
    common::wait_until(
        "active window and X input focus to reach the user's window",
        common::DEADLINE,
        focus,
        |observed| *observed == expected,
    );

    let _ = request
        .focus(window)
        .expect("request focus for the kept window");
    // An immediate read could still see the old focus before xfwm4 handles the request.
    common::xfwm4_has_caught_up(&user.connection, user.root, user.window);
    assert_eq!(
        focus(),
        expected,
        "kept window {} disturbed focus (active window, X input focus)",
        fixture.window
    );

    let hints = fixture
        .connection
        .get_property(
            false,
            fixture.window,
            AtomEnum::WM_HINTS,
            AtomEnum::WM_HINTS,
            0,
            9,
        )
        .unwrap()
        .reply()
        .unwrap()
        .value32()
        .map(Iterator::collect::<Vec<_>>)
        .unwrap_or_default();
    assert!(
        matches!(hints[..], [flags, 0, ..] if flags & 1 != 0),
        "the window still takes the focus: WM_HINTS {hints:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_keep_window_above_rejects_unmanaged_window() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let above = session.window_above().expect("window above facet");
    let result = above.keep_window_above(WindowId::new(0x7fff_fff0));
    assert!(
        matches!(result, Err(BackendError::WindowGone { .. })),
        "an unmanaged window must be WindowGone, got {result:?}"
    );
}

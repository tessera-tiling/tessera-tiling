// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! The send-only operations confirm their work with a fresh re-read: they
//! report `Applied` only when the state changed, and `Partial { observed:
//! None }` when it cannot be confirmed (the contract at
//! `tessera-backend/src/operation.rs`).
//!
//! It runs under the `x11-bare` live session (a private Xvfb with no window
//! manager): with none running, no one processes the client messages and the
//! state can never be confirmed. It never touches a display a window manager
//! already owns, and refuses to run on one.

use tessera_backend::{BackendError, OperationResult, WindowId};
use tessera_core::WorkspaceId;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, PropMode, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use crate::common;

use common::live_window::intern;

/// A send-only operation that cannot confirm its state reports a partial
/// result, never an applied one.
fn assert_unconfirmed<T: std::fmt::Debug>(
    result: Result<OperationResult<T>, BackendError>,
    site: &str,
) {
    match result {
        Ok(OperationResult::Partial { observed: None, .. }) => {}
        other => panic!("{site}: expected Partial with no observation, got {other:?}"),
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn send_only_operations_report_partial_when_the_state_cannot_be_confirmed() {
    if !common::require_profile("reread_contract", &["x11-bare"]) {
        return;
    }

    let (connection, screen_num) = common::connect();
    let root = connection.setup().roots[screen_num].root;

    // Never mutate a display a window manager already owns.
    let wm_check = intern(&connection, "_NET_SUPPORTING_WM_CHECK");
    let occupied = connection
        .get_property(false, root, wm_check, AtomEnum::WINDOW, 0, 1)
        .expect("read _NET_SUPPORTING_WM_CHECK")
        .reply()
        .expect("read _NET_SUPPORTING_WM_CHECK")
        .value32()
        .is_some_and(|mut values| values.next().is_some());
    assert!(
        !occupied,
        "this display already has a window manager; run on an isolated WM-less display"
    );

    // The minimum a window manager would leave behind, so the adapter
    // selects: the supporting window and its name, a desktop list, and a
    // client list holding one never-mapped window.
    let check = connection.generate_id().expect("check window id");
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            check,
            root,
            -100,
            -100,
            10,
            10,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )
        .expect("create check window")
        .check()
        .expect("create check window");
    connection
        .change_property32(
            PropMode::REPLACE,
            root,
            wm_check,
            AtomEnum::WINDOW,
            &[check],
        )
        .expect("set _NET_SUPPORTING_WM_CHECK");
    connection
        .change_property8(
            PropMode::REPLACE,
            check,
            intern(&connection, "_NET_WM_NAME"),
            intern(&connection, "UTF8_STRING"),
            b"xfwm4",
        )
        .expect("set _NET_WM_NAME");
    connection
        .change_property32(
            PropMode::REPLACE,
            root,
            intern(&connection, "_NET_NUMBER_OF_DESKTOPS"),
            AtomEnum::CARDINAL,
            &[4],
        )
        .expect("set _NET_NUMBER_OF_DESKTOPS");

    // Placed far outside the screen: the pointer cannot reach its center,
    // so the warp read can never confirm the move.
    let window = connection.generate_id().expect("window id");
    connection
        .create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            5000,
            5000,
            320,
            240,
            0,
            WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )
        .expect("create window")
        .check()
        .expect("create window");
    connection
        .change_property32(
            PropMode::REPLACE,
            root,
            intern(&connection, "_NET_CLIENT_LIST"),
            AtomEnum::WINDOW,
            &[window],
        )
        .expect("set _NET_CLIENT_LIST");
    connection.sync().expect("sync");

    let session = match tessera_backend_x11::registry().select(None) {
        Ok(session) => session,
        Err(error) => panic!("the adapter must select on this display: {error}"),
    };
    let target = WindowId::new(0xDEAD_BEEF);

    // Nobody processes the message and `_NET_ACTIVE_WINDOW` stays empty.
    let focus = session
        .window_focus_request()
        .expect("the window focus operation");
    assert_unconfirmed(focus.focus(target), "focus");

    // The read sees this window, the pointer cannot reach its center.
    connection
        .change_property32(
            PropMode::REPLACE,
            root,
            intern(&connection, "_NET_ACTIVE_WINDOW"),
            AtomEnum::WINDOW,
            &[window],
        )
        .expect("set _NET_ACTIVE_WINDOW");
    connection.sync().expect("sync");
    assert_unconfirmed(
        focus.warp_pointer(WindowId::new(window.into())),
        "warp_pointer",
    );

    // `_NET_CURRENT_DESKTOP` stays at its initial value.
    let activation = session
        .workspace_activation()
        .expect("the workspace activation operation");
    assert_unconfirmed(activation.activate(WorkspaceId::new(1)), "activate");

    // `_NET_WM_DESKTOP` is never set on the window.
    let movement = session
        .window_workspace_move()
        .expect("the window workspace move operation");
    assert_unconfirmed(
        movement.move_window_to(WindowId::new(window.into()), WorkspaceId::new(1)),
        "move_window_to",
    );
}

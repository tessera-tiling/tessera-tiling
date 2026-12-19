// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! `WindowFullscreen::set_fullscreen` on a live xfwm4: entering real
//! fullscreen is an EWMH `_NET_WM_STATE` ADD of `_NET_WM_STATE_FULLSCREEN`
//! the manager honors, leaving it a REMOVE. Needs the `x11` profile
//! (private Xvfb with Xfwm4); the test opens its own windows on that display.
//!
//! ```text
//! the x11 live session cargo test -p tessera-backend-x11 --test smoke_x11 fullscreen_live:: -- --test-threads=1
//! ```

use crate::common;

use common::live_window::LiveWindow;
use common::wait_for;
use tessera_backend::{BackendError, OperationResult, WindowId};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

fn wm_states(fixture: &LiveWindow) -> Vec<u32> {
    let state = fixture
        .connection
        .intern_atom(false, b"_NET_WM_STATE")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    fixture
        .connection
        .get_property(false, fixture.window, state, AtomEnum::ATOM, 0, 64)
        .unwrap()
        .reply()
        .unwrap()
        .value32()
        .map(Iterator::collect)
        .unwrap_or_default()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_set_fullscreen_enters_and_leaves_real_fullscreen() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let fullscreen = session
        .window_fullscreen()
        .expect("window fullscreen facet");

    let fixture = LiveWindow::builder(b"tessera-fullscreen-live")
        .at(100, 100)
        .size(320, 240)
        .min_size(200, 150)
        .map();
    let window = fixture.id();
    assert!(
        wait_for(common::DEADLINE, || session
            .snapshot()
            .ok()
            .and_then(|s| s.window(window).cloned())
            .is_some()),
        "xfwm4 never observed window"
    );

    // Entering sends once; the manager applies it after the first read, so a
    // repeated call reports Applied once the window is really fullscreen.
    let mut last = None;
    assert!(
        wait_for(common::DEADLINE, || {
            last = fullscreen.set_fullscreen(window, true).ok();
            matches!(last, Some(OperationResult::Applied { .. }))
        }),
        "set_fullscreen(true) never reported Applied, last {last:?}"
    );

    let fullscreen_atom = fixture
        .connection
        .intern_atom(false, b"_NET_WM_STATE_FULLSCREEN")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    assert!(
        wm_states(&fixture).contains(&fullscreen_atom),
        "_NET_WM_STATE lacks FULLSCREEN after enter"
    );

    // Leaving mirrors entering: repeat until the NoOp proves the state is gone.
    let mut last = None;
    assert!(
        wait_for(common::DEADLINE, || {
            last = fullscreen.set_fullscreen(window, false).ok();
            matches!(last, Some(OperationResult::Applied { .. }))
        }),
        "set_fullscreen(false) never reported Applied, last {last:?}"
    );
    assert!(
        !wm_states(&fixture).contains(&fullscreen_atom),
        "_NET_WM_STATE still lists FULLSCREEN after leave"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn live_set_fullscreen_rejects_unmanaged_window() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    let (_connection, _) = common::connect();
    let registry = tessera_backend_x11::registry();
    let session = registry
        .select(None)
        .expect("Xfwm4 must own the isolated X11 session");
    let fullscreen = session
        .window_fullscreen()
        .expect("window fullscreen facet");
    let result = fullscreen.set_fullscreen(WindowId::new(u64::MAX), true);
    assert!(
        matches!(result, Err(BackendError::WindowGone { .. })),
        "an unmanaged window must be WindowGone, got {result:?}"
    );
}

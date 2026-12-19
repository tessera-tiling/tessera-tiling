// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita Preferences window is a normal window: once mapped, the window manager holds
//! no `_NET_WM_STATE_ABOVE` on it, so it never covers the windows the user tiles.
//!
//! Needs a display with a window manager:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test chrome not_above`.

use crate::support::{OpenPreferences, adwaita_look, settle_for, wait_until};
use crate::support::{libadwaita_or_unrun, test_env};
use gtk4::prelude::*;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};

const TEST: &str = "the_preferences_window_is_not_kept_above_the_other_windows";

/// The atoms of the `_NET_WM_STATE` property of the X11 window `xid`.
fn window_state(xid: u32) -> Vec<u32> {
    let (connection, _) = x11rb::connect(None).expect("the private X server accepts a connection");
    let atom = |name: &[u8]| {
        connection
            .intern_atom(false, name)
            .expect("the request is sent")
            .reply()
            .expect("the server answers")
            .atom
    };
    connection
        .get_property(false, xid, atom(b"_NET_WM_STATE"), AtomEnum::ATOM, 0, 64)
        .expect("the request is sent")
        .reply()
        .expect("the server answers")
        .value32()
        .map(Iterator::collect)
        .unwrap_or_default()
}

/// The atom `name` as the server of this process knows it.
fn atom_of(name: &[u8]) -> u32 {
    let (connection, _) = x11rb::connect(None).expect("the private X server accepts a connection");
    connection
        .intern_atom(false, name)
        .expect("the request is sent")
        .reply()
        .expect("the server answers")
        .atom
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preferences_window_is_not_kept_above_the_other_windows() {
    // The atoms live on an X11 window under a window manager: the `x11` live session
    // (Xvfb + xfwm4) runs this, any other profile reports UNRUN.
    if !(test_env::require_profile(TEST, &["x11", "all"]) && libadwaita_or_unrun(TEST)) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(adwaita_look())
            .id("app.tesseratiling.test.notAbove")
            .open();
        assert!(
            wait_until(|| open.window.is_mapped()),
            "the window is mapped"
        );
        // The window manager answers the map with its own state: give it the time.
        settle_for(40, std::time::Duration::from_millis(10));

        let xid = open
            .window
            .surface()
            .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
            .map(|surface| surface.xid())
            .expect("the window has an X11 surface");
        let above = atom_of(b"_NET_WM_STATE_ABOVE");
        let state = window_state(u32::try_from(xid).expect("an X11 id fits 32 bits"));
        assert!(
            !state.contains(&above),
            "the Preferences window is not above the others; its _NET_WM_STATE holds {state:?}"
        );
    });
}

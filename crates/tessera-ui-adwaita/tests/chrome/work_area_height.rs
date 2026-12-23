// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window takes its height back when a panel that cut the work area leaves.

use crate::support::{OpenPreferences, adwaita_look, settle_until, synced, test_env, window_frame};

use gtk4::prelude::*;
use tessera_ui::toolkit::layout::WindowSpec;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, PropMode, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const HEIGHT: i32 = WindowSpec::PREFERENCES.height() as i32;
/// Between the minimum height of the window and the height it asks for.
const SHORT: i32 = 680;

/// A dock at the bottom of the screen that leaves `left` px above it.
fn dock(conn: &RustConnection, screen: usize, left: i32) -> u32 {
    let screen = &conn.setup().roots[screen];
    let (width, height) = (screen.width_in_pixels, screen.height_in_pixels);
    let strut = height - left as u16;
    let window = conn.generate_id().unwrap();
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        window,
        screen.root,
        0,
        left as i16,
        width,
        strut,
        0,
        WindowClass::INPUT_OUTPUT,
        x11rb::COPY_FROM_PARENT,
        &CreateWindowAux::new(),
    )
    .unwrap();
    let atom = |name: &str| {
        let cookie = conn.intern_atom(false, name.as_bytes()).unwrap();
        cookie.reply().unwrap().atom
    };
    conn.change_property32(
        PropMode::REPLACE,
        window,
        atom("_NET_WM_WINDOW_TYPE"),
        AtomEnum::ATOM,
        &[atom("_NET_WM_WINDOW_TYPE_DOCK")],
    )
    .unwrap();
    let (width, strut) = (u32::from(width), u32::from(strut));
    conn.change_property32(
        PropMode::REPLACE,
        window,
        atom("_NET_WM_STRUT_PARTIAL"),
        AtomEnum::CARDINAL,
        &[0, 0, 0, strut, 0, 0, 0, 0, 0, 0, 0, width - 1],
    )
    .unwrap();
    conn.map_window(window).unwrap();
    conn.sync().unwrap();
    window
}

fn work_area_height(window: &gtk4::ApplicationWindow) -> i32 {
    let surface = window.surface().expect("the mapped window has a surface");
    WidgetExt::display(window)
        .monitor_at_surface(&surface)
        .and_downcast::<gdk4_x11::X11Monitor>()
        .expect("the window is on an X11 monitor")
        .workarea()
        .height()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preferences_window_recovers_after_work_area_grows() {
    const TEST: &str = "the_preferences_window_recovers_after_work_area_grows";
    if !test_env::require_profile(TEST, &["x11", "x11-panel"]) {
        return;
    }
    synced(|| {
        gtk4::init().expect("GTK display is available");
        let (conn, screen) = RustConnection::connect(None).expect("the X display");
        let open = OpenPreferences::builder(adwaita_look())
            .id("work_area_height")
            .open();
        let window = &open.window;
        settle_until("the opening height", || window.height() == HEIGHT);

        let panel = dock(&conn, screen, SHORT);
        settle_until("the window manager to cut the work area", || {
            work_area_height(window) <= SHORT
        });
        window.queue_resize();
        settle_until("the window to fit the work area", || {
            window_frame(window).size.1 == work_area_height(window)
        });

        conn.destroy_window(panel).unwrap();
        conn.sync().unwrap();
        settle_until("the asked height to return", || window.height() == HEIGHT);
        assert!(window_frame(window).size.1 <= work_area_height(window));
    });
}

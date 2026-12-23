// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
#[ignore = "private desktop with two test windows"]
fn first_start_keeps_both_frames_until_answered() {
    tessera_app_test_support::test_env::require_disposable_login();
    if !crate::common::test_env::require_profile("xfwm4_first_start_live", &["x11"]) {
        return;
    }
    for scenario in first_start::SCENARIOS {
        let dir = tempfile::tempdir().unwrap();
        use crate::common::x11_session;
        use x11rb::connection::Connection;
        let display = std::env::var("DISPLAY").unwrap();
        let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
        let root = conn.setup().roots[screen].root;
        let windows = ["welcome-a", "welcome-b"]
            .map(|title| x11_session::map_titled_window(&display, title).unwrap());
        first_start::check(dir.path(), scenario, || {
            if scenario == "login" {
                use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
                let atom = conn
                    .intern_atom(true, b"_NET_FRAME_EXTENTS")
                    .unwrap()
                    .reply()
                    .unwrap()
                    .atom;
                for window in &windows {
                    let reply = conn
                        .get_property(false, window.id(), atom, AtomEnum::CARDINAL, 0, 4)
                        .unwrap()
                        .reply()
                        .unwrap();
                    let edges: Vec<_> = reply.value32().unwrap().collect();
                    assert_eq!(edges.len(), 4);
                    assert!(edges[2] > edges[3], "missing Xfce title bar: {edges:?}");
                }
            }
            windows
                .each_ref()
                .map(|window| x11_session::read_visible_frame(&conn, root, window.id()).unwrap())
        });
    }
}

#[path = "../smoke_shared/first_start.rs"]
mod first_start;

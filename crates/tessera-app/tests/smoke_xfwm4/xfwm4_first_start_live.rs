// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
#[ignore = "private desktop with two test windows"]
fn first_start_keeps_both_frames_until_answered() {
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
            windows
                .each_ref()
                .map(|window| x11_session::read_visible_frame(&conn, root, window.id()).unwrap())
        });
    }
}

#[path = "../smoke_shared/first_start.rs"]
mod first_start;

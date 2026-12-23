// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
#[ignore = "private desktop with two test windows"]
fn first_start_keeps_both_frames_until_answered() {
    tessera_app_test_support::test_env::require_disposable_login();
    if !crate::common::test_env::require_profile("kwin_first_start_live", &["kwin-wayland"]) {
        return;
    }
    for scenario in first_start::SCENARIOS {
        let dir = tempfile::tempdir().unwrap();
        use crate::common::x11_session;
        use x11rb::connection::Connection;
        let display = super::kwin_drag_retile_live::xwayland_display();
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

#[test]
#[ignore = "dedicated VM prepared without the integration"]
fn first_start_consent_keeps_the_question_open() {
    tessera_app_test_support::test_env::require_disposable_login();
    if !crate::common::test_env::require_profile("kwin_first_start_live", &["kwin-wayland"]) {
        return;
    }
    if std::env::var("TESSERA_FIRST_START_MISSING").as_deref() != Ok("kwin") {
        return;
    }
    use crate::common::x11_session;
    use x11rb::connection::Connection;
    let dir = tempfile::tempdir().unwrap();
    let display = super::kwin_drag_retile_live::xwayland_display();
    let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let windows = ["welcome-install-a", "welcome-install-b"]
        .map(|title| x11_session::map_titled_window(&display, title).unwrap());
    first_start::check(dir.path(), "kwin", || {
        windows
            .each_ref()
            .map(|window| x11_session::read_visible_frame(&conn, root, window.id()).unwrap())
    });
}

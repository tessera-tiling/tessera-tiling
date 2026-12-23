// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
#[ignore = "private desktop with two test windows"]
fn first_start_keeps_both_frames_until_answered() {
    tessera_app_test_support::test_env::require_disposable_login();
    if !crate::common::test_env::require_profile("gnome_first_start_live", &["gnome-wayland"]) {
        return;
    }
    for scenario in first_start::SCENARIOS {
        let dir = tempfile::tempdir().unwrap();
        use tessera_backend_gnome::doubles::gnome_live::{
            Client, connect_observer, observed_frames, socket, window_titled,
        };
        let titles = ["welcome-a", "welcome-b"];
        let _clients = titles.map(|title| Client::spawn(&[], dir.path(), title));
        let (mut observer, _) = connect_observer(&socket());
        let ids = titles.map(|title| window_titled(&mut observer, title).window.raw());
        drop(observer);
        first_start::check(dir.path(), scenario, || {
            observed_frames(&socket(), &ids)
                .expect("both test windows")
                .try_into()
                .unwrap()
        });
    }
}

#[path = "../smoke_shared/first_start.rs"]
mod first_start;

#[test]
#[ignore = "dedicated VM prepared without the integration"]
fn first_start_consent_keeps_the_question_open() {
    tessera_app_test_support::test_env::require_disposable_login();
    if !crate::common::test_env::require_profile("gnome_first_start_live", &["gnome-wayland"]) {
        return;
    }
    if std::env::var("TESSERA_FIRST_START_MISSING").as_deref() != Ok("gnome") {
        return;
    }
    use crate::common::x11_session;
    use x11rb::connection::Connection;
    let dir = tempfile::tempdir().unwrap();
    let display = std::env::var("DISPLAY").expect("Xwayland display");
    let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
    let root = conn.setup().roots[screen].root;
    let windows = ["welcome-install-a", "welcome-install-b"]
        .map(|title| x11_session::map_titled_window(&display, title).unwrap());
    first_start::check(dir.path(), "gnome", || {
        windows
            .each_ref()
            .map(|window| x11_session::read_visible_frame(&conn, root, window.id()).unwrap())
    });
}

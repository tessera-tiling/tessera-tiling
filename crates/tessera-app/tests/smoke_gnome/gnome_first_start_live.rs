// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
#[ignore = "private desktop with two test windows"]
fn first_start_keeps_both_frames_until_answered() {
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

// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::{Duration, Instant};

use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_test_support::own_windows::{OwnWindows, mac_front_pid, wait_for_mac_app};

pub fn run() {
    tessera_backend_test_support::live_session::needs_disposable_desktop(
        "only_the_frontmost_apps_focused_window_is_active",
    );
    let client = SystemAxClient::new();
    assert!(client.is_process_trusted(), "needs Accessibility trust");
    let mut own = OwnWindows::default();
    let settled = |pid| {
        let deadline = Instant::now() + Duration::from_secs(25);
        assert!(
            wait_for_mac_app(pid, deadline),
            "fixture did not reach the application list"
        );
        loop {
            let windows = client.windows().expect("windows");
            if windows.iter().any(|w| w.pid == Some(pid)) && mac_front_pid() == Some(pid) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "fixture {pid} did not become frontmost"
            );
            wait_for_mac_app(pid, deadline);
        }
    };
    let background = own.open(&["tessera-active-a"]);
    settled(background);
    let beside = || {
        client
            .windows()
            .expect("windows")
            .into_iter()
            .find(|w| w.pid == Some(background))
            .map(|w| (w.frame, w.title))
            .expect("the background window is still listed")
    };
    let untouched = beside();
    let front = own.open(&["tessera-active-b"]);
    settled(front);
    let windows = client.windows().expect("windows");
    let focused: Vec<_> = windows.iter().filter(|w| w.focused).collect();
    assert_eq!(focused.len(), 1, "exactly one active window");
    assert_eq!(focused[0].pid, Some(front), "the frontmost app owns it");
    assert_eq!(beside(), untouched, "the background window changed");
    println!("macos_active_window_live: ok");
}

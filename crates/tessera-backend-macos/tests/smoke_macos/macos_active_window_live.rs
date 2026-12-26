// SPDX-License-Identifier: GPL-3.0-or-later
//! Real `AXUIElement` smoke: with two apps open and app B in front, only B's focused window
//! is "active" in the snapshot.
//!
//! Needs Accessibility trust for the process running it, so it is ignored by default.
//! `cargo test -p tessera-backend-macos --test smoke_macos -- --ignored --nocapture`.
//! Opens two applications of its own, stops only those, and never asks for Automation permission.
#![cfg(target_os = "macos")]

use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_test_support::own_windows::OwnWindows;

/// The process id of the frontmost application.
fn front_pid() -> Option<u32> {
    let sh = "lsappinfo info -only pid \"$(lsappinfo front)\"";
    let out = Command::new("sh")
        .args(["-c", sh])
        .output()
        .expect("lsappinfo");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .strip_prefix("\"pid\"=")?
        .parse()
        .ok()
}

#[test]
#[ignore = "needs Accessibility trust; run: cargo test -p tessera-backend-macos --test smoke_macos -- --ignored"]
fn only_the_frontmost_apps_focused_window_is_active() {
    let client = SystemAxClient::new();
    assert!(client.is_process_trusted(), "needs Accessibility trust");
    let mut own = OwnWindows::default();
    let background = own.open(&["tessera-active-a"]);
    let deadline = Instant::now() + Duration::from_secs(25);
    let settled = |front: u32| {
        while !client
            .windows()
            .expect("windows")
            .iter()
            .any(|w| w.pid == Some(front))
            || front_pid() != Some(front)
        {
            assert!(
                Instant::now() < deadline,
                "{front} never came to the front: {:?}",
                front_pid()
            );
            sleep(Duration::from_millis(200));
        }
    };
    settled(background);
    let front = own.open(&["tessera-active-b"]);
    settled(front);
    // Let the front app's window become main/key before the read.
    sleep(Duration::from_millis(1500));

    let windows = client.windows().expect("windows");
    let focused: Vec<_> = windows.iter().filter(|w| w.focused).collect();
    assert!(
        windows.iter().any(|w| w.pid == Some(background)),
        "the background window is still listed"
    );
    assert_eq!(focused.len(), 1, "exactly one active window");
    assert_eq!(focused[0].pid, Some(front), "the frontmost app owns it");
}

#[test]
#[ignore = "needs Accessibility trust and a desktop where nobody works"]
fn explicit_focus_restores_a_minimized_window() {
    tessera_backend_test_support::live_session::needs_disposable_desktop(
        "explicit_focus_restores_a_minimized_window",
    );
    use std::sync::Arc;
    use tessera_backend::facets::WindowFocusRequest;
    use tessera_backend_macos::MacOsAxSession;

    let client = Arc::new(SystemAxClient::new());
    assert!(client.is_process_trusted());
    let mut own = OwnWindows::default();
    let pid = own.open(&["tessera-focus-restore"]);
    let deadline = Instant::now() + Duration::from_secs(25);
    let id = loop {
        if let Some(window) = client
            .windows()
            .expect("inventory")
            .iter()
            .find(|w| w.pid == Some(pid) && w.focused)
        {
            break window.window_id;
        }
        assert!(Instant::now() < deadline, "test window never became active");
        sleep(Duration::from_millis(200));
    };
    let session = MacOsAxSession::new(client.clone());
    client
        .set_minimized(id, true)
        .expect("minimize test window");
    while !client.window(id).expect("test window").minimized {
        assert!(Instant::now() < deadline, "test window never minimized");
        sleep(Duration::from_millis(200));
    }
    let outcome = session.focus(id).expect("request focus");
    loop {
        let window = client.window(id).expect("test window");
        if !window.minimized && window.focused && front_pid() == Some(pid) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "focus did not settle: {outcome:?}"
        );
        sleep(Duration::from_millis(200));
    }
}

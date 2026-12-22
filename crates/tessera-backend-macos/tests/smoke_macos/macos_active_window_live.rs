// SPDX-License-Identifier: GPL-3.0-or-later
//! Real `AXUIElement` smoke: with two apps open and app B in front, only B's focused window
//! is "active" in the snapshot.
//!
//! Needs Accessibility trust for the process running it, so it is ignored by default.
//! `cargo test -p tessera-backend-macos --test smoke_macos -- --ignored --nocapture`.
//! Opens TextEdit (app A) and Calculator (app B); prints `UNRUN` when one of them already runs,
//! stops only the processes this test started, and never asks for Automation permission.
#![cfg(target_os = "macos")]

use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_test_support::own_apps::{OwnApps, refusal};

const A: (&str, &str) = ("TextEdit", "com.apple.TextEdit");
const B: (&str, &str) = ("Calculator", "com.apple.calculator");

fn front_name() -> String {
    let sh = "lsappinfo info -only name \"$(lsappinfo front)\"";
    let out = Command::new("sh")
        .args(["-c", sh])
        .output()
        .expect("lsappinfo");
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn program(name: &str) -> String {
    format!("/System/Applications/{name}.app/Contents/MacOS/{name}")
}

#[test]
#[ignore = "needs Accessibility trust; run: cargo test -p tessera-backend-macos --test smoke_macos -- --ignored"]
fn only_the_frontmost_apps_focused_window_is_active() {
    let client = SystemAxClient::new();
    assert!(client.is_process_trusted(), "needs Accessibility trust");
    if let Some(reason) = refusal(&[A.0, B.0]) {
        tessera_backend_test_support::live_session::skip("macos_active_window", &reason);
        return;
    }
    let mut apps = OwnApps::default();
    let file = std::env::temp_dir().join("tessera-active-window.txt");
    std::fs::write(&file, "x").expect("temp file");
    // No restored windows: they would be documents of the user.
    let fresh = ["-ApplePersistenceIgnoreState".as_ref(), "YES".as_ref()];
    apps.start(program(A.0), &[fresh[0], fresh[1], file.as_os_str()]);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !client
        .windows()
        .expect("windows")
        .iter()
        .any(|w| w.app_id == A.1)
    {
        assert!(Instant::now() < deadline, "{} opened no window", A.0);
        sleep(Duration::from_millis(100));
    }
    apps.start(program(B.0), &fresh);

    let deadline = Instant::now() + Duration::from_secs(15);
    let windows = loop {
        let windows = client.windows().expect("windows");
        let has = |id: &str| windows.iter().any(|w| w.app_id == id);
        if has(A.1) && has(B.1) && front_name().contains(B.0) {
            // Let the front app's window become main/key before the read.
            sleep(Duration::from_millis(1500));
            break client.windows().expect("windows");
        }
        assert!(
            Instant::now() < deadline,
            "apps never settled: {}",
            front_name()
        );
        sleep(Duration::from_millis(200));
    };
    for w in &windows {
        println!(
            "app={} pid={:?} focused={} title={:?}",
            w.app_id, w.pid, w.focused, w.title
        );
    }
    let focused: Vec<_> = windows.iter().filter(|w| w.focused).collect();
    let a_focused = windows.iter().any(|w| w.app_id == A.1 && w.focused);
    println!(
        "front={} A(background).focused={a_focused} focused_total={}",
        front_name(),
        focused.len()
    );
    assert_eq!(focused.len(), 1, "exactly one active window");
    assert_eq!(focused[0].app_id, B.1, "the frontmost app owns it");
    let _ = std::fs::remove_file(file);
}

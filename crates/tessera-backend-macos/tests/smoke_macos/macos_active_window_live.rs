// SPDX-License-Identifier: GPL-3.0-or-later
//! Real `AXUIElement` smoke: with two apps open and app B in front, only B's focused window
//! is "active" in the snapshot.
//!
//! Needs Accessibility trust for the process running it, so it is ignored by default.
//! `cargo test -p tessera-backend-macos --test smoke_macos -- --ignored --nocapture`.
//! Opens TextEdit (app A) and Calculator (app B); quits only the apps this test launched,
//! by pid, and never asks for Automation permission.
#![cfg(target_os = "macos")]

use std::process::Command;
use std::thread::sleep;
use std::time::{Duration, Instant};

use tessera_backend_macos::client::{AxClient, SystemAxClient};

const A: (&str, &str) = ("TextEdit", "com.apple.TextEdit");
const B: (&str, &str) = ("Calculator", "com.apple.calculator");

fn pid_of(name: &str) -> Option<u32> {
    let out = Command::new("pgrep").args(["-x", name]).output().ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .next()?
        .parse()
        .ok()
}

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

/// Quits the apps this test launched, by pid, when dropped.
struct Launched(Vec<u32>);

impl Drop for Launched {
    fn drop(&mut self) {
        for pid in &self.0 {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
    }
}

fn open(name: &str, file: Option<&str>, launched: &mut Launched) {
    let was_running = pid_of(name).is_some();
    let mut cmd = Command::new("open");
    cmd.args(["-a", name]);
    cmd.args(file);
    assert!(cmd.status().expect("open").success());
    let deadline = Instant::now() + Duration::from_secs(10);
    while pid_of(name).is_none() && Instant::now() < deadline {
        sleep(Duration::from_millis(100));
    }
    if !was_running {
        launched.0.extend(pid_of(name));
    }
}

#[test]
#[ignore = "needs Accessibility trust; run: cargo test -p tessera-backend-macos --test smoke_macos -- --ignored"]
fn only_the_frontmost_apps_focused_window_is_active() {
    let client = SystemAxClient::new();
    assert!(client.is_process_trusted(), "needs Accessibility trust");
    let mut launched = Launched(Vec::new());
    let file = std::env::temp_dir().join("tessera-active-window.txt");
    std::fs::write(&file, "x").expect("temp file");
    open(A.0, file.to_str(), &mut launched);
    open(B.0, None, &mut launched);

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

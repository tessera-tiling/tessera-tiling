// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Terminals take only whole character cells. On a real GNOME Shell the real `tessera` binary tiles
//! two xterms (X11) and the terminal of GNOME (Wayland), and each must stand in its own place.

use std::process::Stdio;

use crate::common::test_env;
use crate::gnome_drag_retile_live::{assert_fixture_ready, scratch};
use crate::gnome_live::{Client, observed_windows, socket, wait_for};
use crate::live_harness::{Controller, any_overlap, tessera};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn terminals_with_size_steps_are_tiled_apart() {
    if !test_env::require_profile("gnome_size_steps_live", &["gnome-wayland"]) {
        return;
    }
    let (dir, config) = scratch();
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        "layouts: [tall]\nfloat-small-windows: false\n",
    )
    .unwrap();
    assert_fixture_ready();

    let _terminals = [
        Client::spawn_program("xterm", &["-e", "sleep 300"]),
        // Held at the lower right corner, so Mutter fits its size from that corner.
        Client::spawn_program("xterm", &["-geometry", "80x24-0-0", "-e", "sleep 300"]),
        Client::spawn_program("ptyxis", &["--standalone", "--new-window"]),
    ];
    let frames = || {
        let windows = observed_windows(&socket())?;
        (windows.len() == 3).then(|| {
            windows
                .into_iter()
                .map(|(_, frame)| frame)
                .collect::<Vec<_>>()
        })
    };
    let before = wait_for("three terminals", frames);

    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let _controller = Controller(
        tessera(
            env!("CARGO_BIN_EXE_tessera"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    );

    let mut last = before.clone();
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while last == before || any_overlap(&last) {
        assert!(
            std::time::Instant::now() < end,
            "the terminals are not tiled apart: before {before:?}, now {last:?}"
        );
        std::thread::sleep(std::time::Duration::from_millis(200));
        last = frames().unwrap_or(last);
    }
    eprintln!("terminals tiled: before {before:?}, now {last:?}");
}

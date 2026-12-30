// SPDX-License-Identifier: GPL-3.0-or-later
//! A main pane count set in the preferences retiles the real windows once and survives a
//! controller restart, in the `gnome-wayland` live session.

#![cfg(target_os = "linux")]

use std::process::Stdio;

use crate::common;
use crate::gnome_drag_retile_live::{assert_fixture_ready, scratch};
use crate::live_harness::{Controller, tessera};
use common::test_env;
use gnome_live::{Client, connect_observer, observed_frames, socket, window_titled};
use tessera_backend_gnome::doubles::gnome_live;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_main_pane_count_set_in_the_preferences_retiles_once_and_survives_a_restart_live() {
    if !test_env::require_profile("gnome_prefs_main_pane_live", &["gnome-wayland"]) {
        return;
    }
    let (dir, config) = scratch();
    assert_fixture_ready();
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        "tiling-enabled: true\nlayouts:\n  - tall\n",
    )
    .unwrap();
    let titles = ["tessera-pane-a", "tessera-pane-b", "tessera-pane-c"];
    let _windows: Vec<_> = titles
        .iter()
        .map(|title| Client::spawn(&[], &dir, title))
        .collect();
    let (mut observer, _epoch) = connect_observer(&socket());
    let ids: Vec<u64> = titles
        .iter()
        .map(|title| window_titled(&mut observer, title).window.raw())
        .collect();
    drop(observer);

    let runtime = std::env::var("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR");
    let control = std::path::Path::new(&runtime).join("tessera-control.sock");
    let start = || {
        let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
        Controller(
            tessera(
                tessera_app_test_support::harness::cli::cli_test_binary()
                    .to_str()
                    .expect("UTF-8 executable path"),
                env!("CARGO_TARGET_TMPDIR"),
                &config,
            )
            .args(["--autostart", "--log"])
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .expect("the tessera binary starts"),
        )
    };
    common::preferences_control::main_pane_change_retiles_once_and_survives_a_restart(
        &control,
        || observed_frames(&socket(), &ids).unwrap_or_default(),
        start,
    );
}

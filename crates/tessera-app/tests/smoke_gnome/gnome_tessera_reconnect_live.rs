// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `tessera` binary keeps tiling on a real (headless) GNOME Shell when the extension
//! goes away and comes back: the `gnome-wayland` live session runs `<this test binary>`. The extension
//! is disabled and enabled again through the Shell (what a user, or the lock screen, does) while
//! one controller process runs, never restarted by the test: it stays up for longer than the
//! backend failure streak that would end it, then tiles a window opened after the extension
//! returned, under the new epoch.
//!
//! A killed Shell is not covered here on purpose: the controller's GTK connection to the
//! Wayland display breaks with it and GDK ends the process (on a real GNOME Wayland session the
//! session ends with the Shell). That restart is proven on the driver itself, which owns the
//! reconnection, by `wayland_driver_restart` in `tessera-backend-gnome`.
//!
//! What is checked is the state the extension OBSERVES afterwards (frames read back from the
//! Shell by a second connection), never what Tessera says it sent. Outside the profile the test
//! reports UNRUN.

use std::process::Stdio;
use std::time::Duration;

use tessera_core::geometry::Rect;

#[allow(unused_imports)]
use crate::common;
use crate::gnome_live;
use crate::live_harness;
use common::test_env;

use gnome_live::{
    Client, connect_observer, extension_call, extension_state, observed_frames, observed_windows,
    socket, wait_for, window_titled,
};
use live_harness::{Controller, any_overlap, tessera};

/// Exceed the core failure streak by four heartbeat ticks for a definite outage.
const OUTAGE: Duration = tessera_core::timing::HEARTBEAT
    .saturating_mul(tessera_core::backoff::BACKEND_FAILURE_LIMIT + 4);

/// Waits until the windows `ids` sit apart, as the Shell reports them to an observer.
fn wait_apart(ids: &[u64], what: &str) {
    wait_for(what, || {
        let frames = observed_frames(&socket(), ids)?;
        (!any_overlap(&frames)).then_some(())
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tessera_survives_the_extension_going_away_and_tiles_again() {
    if !test_env::require_profile("gnome_tessera_reconnect_live", &["gnome-wayland"]) {
        return;
    }
    let dir = std::env::temp_dir().join(format!("tessera-gnome-reconnect-{}", std::process::id()));
    let config = dir.join("config");
    std::fs::create_dir_all(&config).unwrap();
    // The first session: the controller tiles what is open.
    let _first = [
        Client::spawn(&[], &dir, "tessera-rc-a"),
        Client::spawn(&[], &dir, "tessera-rc-b"),
        Client::spawn(&[], &dir, "tessera-rc-c"),
    ];
    // The observer is read-only and holds no controller slot, so it can read the Shell next to
    // the controller; every poll after the controller starts dials a fresh one, which stays valid
    // while the extension is away and back.
    let mut watcher = connect_observer(&socket()).0;
    let first_titles = ["tessera-rc-a", "tessera-rc-b", "tessera-rc-c"];
    let first_ids: Vec<u64> = first_titles
        .iter()
        .map(|title| window_titled(&mut watcher, title).window.raw())
        .collect();
    // Control: with no controller the windows settle overlapping, so "apart" later proves Tessera.
    std::thread::sleep(Duration::from_secs(2));
    let frames: Vec<Rect> = first_titles
        .iter()
        .map(|title| window_titled(&mut watcher, title).frame)
        .collect();
    assert!(any_overlap(&frames), "control: already apart: {frames:?}");
    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let mut controller = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    );
    let report = |what: &str| {
        let log = std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default();
        format!("{what}\n--- tessera log ---\n{log}")
    };

    if std::panic::catch_unwind(|| wait_apart(&first_ids, "the first windows tiled apart")).is_err()
    {
        panic!("{}", report("the first windows were not tiled apart"));
    }

    // 1. The extension goes away: the socket stops answering, the controller does not die.
    assert!(extension_call("DisableExtension"), "the Shell refused");
    wait_for("the extension to read as inactive", || {
        (extension_state() == Some(2.0)).then_some(())
    });
    std::thread::sleep(OUTAGE);
    assert!(
        controller.alive(),
        "{}",
        report("the controller ended while the extension was away")
    );

    // It comes back, and a window opened afterwards is tiled by the same controller.
    assert!(extension_call("EnableExtension"), "the Shell refused");
    wait_for("the extension to be active again", || {
        (extension_state() == Some(1.0)).then_some(())
    });
    let _fourth = Client::spawn(&[], &dir, "tessera-rc-d");
    // The fourth window is the one id the controller lists that the first session did not have.
    let apart = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for(
            "four windows tiled apart after the extension returned",
            || {
                let windows = observed_windows(&socket())?;
                let frames: Vec<Rect> = windows.iter().map(|(_, frame)| *frame).collect();
                (windows.len() == 4
                    && windows.iter().any(|(id, _)| !first_ids.contains(id))
                    && !any_overlap(&frames))
                .then_some(())
            },
        );
    }));
    assert!(
        apart.is_ok() && controller.alive(),
        "{}",
        report("the controller did not tile after the extension was enabled again")
    );
}

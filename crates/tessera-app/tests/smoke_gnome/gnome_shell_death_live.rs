// SPDX-License-Identifier: GPL-3.0-or-later
//! What a dead compositor does to the real `tessera` binary on a real (headless) GNOME Shell:
//! the `gnome-wayland` live session runs `<this test binary>`. It is its own binary, hence its own
//! container run, because it kills the profile's Shell. Outside the profile it reports UNRUN.
//!
//! GTK/GDK, not Tessera, ends the process: its Wayland event source meets the broken connection
//! and exits the process with status 1, without giving the
//! application a chance to suspend (the controller's own redial only covers a lost extension,
//! where the connection survives, and `wayland_driver_restart` exercises just that on the driver;
//! it does not prove the `tessera` process survives a dead Shell). This test pins what is
//! observable: a process with a window open ends by itself (it neither hangs
//! nor dies by a signal), with status 1; and a `tessera` started after the Shell
//! is back serves again, tiling a window of the new session.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use rustix::process::{Pid, Signal, kill_process};
use tessera_core::geometry::Rect;

#[allow(unused_imports)]
use crate::common;
use crate::gnome_live;
use crate::live_harness;
use common::test_env;

use gnome_live::{
    Client, connect_observer, extension_state, observed_frames, shell_answers, socket, wait_for,
    window_titled,
};
use live_harness::{Controller, any_overlap, tessera};
use tessera_backend_gnome::doubles::shell_process::{shell_pids, start_replacement_shell};

/// A `tessera` process whose output goes to `log`.
fn spawn(config: &Path, log: &Path, args: &[&str]) -> Controller {
    let log = std::fs::File::create(log).unwrap();
    Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            config,
        )
        .args(args)
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_dead_shell_ends_the_gtk_process_and_a_new_tessera_serves_the_new_one() {
    if !test_env::require_profile("gnome_shell_death_live", &["gnome-wayland"]) {
        return;
    }
    if !tessera_backend_test_support::live_session::throwaway_shell("gnome_shell_death_live") {
        return;
    }
    let dir = std::env::temp_dir().join(format!("tessera-gnome-death-{}", std::process::id()));
    let config = dir.join("config");
    std::fs::create_dir_all(&config).unwrap();

    // A Tessera window (the preferences) is open on the Shell, as read through the extension.
    let log = dir.join("preferences.log");
    let mut preferences = spawn(&config, &log, &["--preferences"]);
    let (mut watcher, _) = connect_observer(&socket());
    wait_for("the Tessera window in the Shell", || {
        let snapshot = watcher.fetch_snapshot().ok()?;
        snapshot
            .windows
            .iter()
            .any(|info| {
                watcher
                    .window_metadata(info.window)
                    .is_some_and(|m| m.class.to_lowercase().contains("tessera"))
            })
            .then_some(())
    });
    assert!(
        matches!(preferences.0.try_wait(), Ok(None)),
        "the preferences ended before the Shell died"
    );

    // The Shell dies as a crash does: SIGKILL, nothing cleaned up.
    let victims = shell_pids();
    assert!(!victims.is_empty(), "no gnome-shell to kill");
    for pid in &victims {
        kill_process(
            Pid::from_raw(i32::try_from(*pid).unwrap()).unwrap(),
            Signal::KILL,
        )
        .expect("kill gnome-shell");
    }
    wait_for("the gnome-shell to exit", || {
        shell_pids().is_empty().then_some(())
    });

    // GDK ends the process: status 1 (not a signal, not a hang).
    let status = preferences
        .exited_within(Duration::from_secs(20))
        .expect("the process with a window on a dead Shell neither exited nor hung up");
    let report = std::fs::read_to_string(&log).unwrap_or_default();
    assert_eq!(status.code(), Some(1), "{status:?}\n{report}");

    // The Shell comes back; a Tessera started then serves the new session.
    start_replacement_shell();
    wait_for("the new Shell on the bus", || shell_answers().then_some(()));
    wait_for("the extension active in the new Shell", || {
        (extension_state() == Some(1.0)).then_some(())
    });
    let _windows = [
        Client::spawn(&[], &dir, "tessera-sd-a"),
        Client::spawn(&[], &dir, "tessera-sd-b"),
    ];
    // The observer is read-only and holds no controller slot, so it can read the Shell next to
    // the controller; the frames afterwards come from a fresh observer.
    let (mut observer, _) = connect_observer(&socket());
    let titles = ["tessera-sd-a", "tessera-sd-b"];
    let ids: Vec<u64> = titles
        .iter()
        .map(|title| window_titled(&mut observer, title).window.raw())
        .collect();
    // Control: with no controller the windows settle overlapping, so "apart" later proves Tessera.
    std::thread::sleep(Duration::from_secs(2));
    let frames: Vec<Rect> = titles
        .iter()
        .map(|title| window_titled(&mut observer, title).frame)
        .collect();
    assert!(any_overlap(&frames), "control: already apart: {frames:?}");
    let controller_log = dir.join("controller.log");
    let mut controller = spawn(
        &config,
        &controller_log,
        &["--autostart", "--tiling-enabled", "--log"],
    );
    wait_for("the new Tessera to tile the new session", || {
        let frames = observed_frames(&socket(), &ids)?;
        (!any_overlap(&frames)).then_some(())
    });
    assert!(
        matches!(controller.0.try_wait(), Ok(None)),
        "the controller ended:\n{}",
        std::fs::read_to_string(&controller_log).unwrap_or_default()
    );
}

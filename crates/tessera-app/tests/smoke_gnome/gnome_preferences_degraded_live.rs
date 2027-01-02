// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `tessera` binary on a real (headless) GNOME Shell whose Tessera extension has been
//! removed: the `gnome-wayland` live session runs `<this test binary>`. The preferences window must
//! open (and stay open) so the reader can install the extension, while the daemon keeps
//! waiting. Outside that profile the test reports UNRUN.
//!
//! The window itself is looked at, not inferred: when `TESSERA_LIVE_SHOT` names a file, a frame
//! of the compositor's first monitor is saved there by `.github/workflows/containers/gnome-session/screencast.py`.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use tessera_i18n::Localizer;

#[allow(unused_imports)]
use crate::common;
use crate::live_harness;
use common::test_env;

use live_harness::{Controller, tessera};

fn status_text(config: &Path) -> String {
    let output = tessera(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
        env!("CARGO_TARGET_TMPDIR"),
        config,
    )
    .args(["gnome-extension", "status"])
    .output()
    .unwrap();
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_open_without_the_extension_and_the_daemon_waits() {
    if !test_env::require_profile("gnome_preferences_degraded_live", &["gnome-wayland"]) {
        return;
    }
    if !tessera_backend_test_support::live_session::throwaway_shell(
        "gnome_preferences_degraded_live",
    ) {
        return;
    }
    let dir = std::env::temp_dir().join(format!("tessera-gnome-degraded-{}", std::process::id()));
    let config = dir.join("config");
    std::fs::create_dir_all(&config).unwrap();

    // Start from what the container prepared (the shipped extension, enabled), and remove it
    // the way the user would.
    let removed = tessera(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
        env!("CARGO_TARGET_TMPDIR"),
        &config,
    )
    .args(["gnome-extension", "remove", "--yes"])
    .output()
    .unwrap();
    assert!(
        removed.status.success(),
        "gnome-extension remove: {}{}",
        String::from_utf8_lossy(&removed.stdout),
        String::from_utf8_lossy(&removed.stderr)
    );
    let status = status_text(&config);
    let current = Localizer::with_locale("en")
        .text_with_pairs("cli-gnome-ext-status-current", &[("path", String::new())]);
    let installed = current.split(" (").next().unwrap();
    assert!(
        !status.contains(installed),
        "the extension is still installed: {status}"
    );

    let mut daemon = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--log"])
        .stdin(Stdio::null())
        .spawn()
        .unwrap(),
    );
    assert!(daemon.exited_within(Duration::from_secs(5)).is_none());
    drop(daemon);

    // The preferences window opens and stays open.
    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let window = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        // With the decision about tiling given: the question of a first start would open instead.
        .args(["--preferences", "--tiling-enabled", "--log"])
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    );
    let mut window = window;
    crate::integration_window::expect_window(
        window.0.id(),
        Duration::from_secs(8),
        &[
            "Areas and windows",
            "The GNOME integration is missing",
            "Install…",
        ],
    );
    if let Some(exit) = window.exited_within(Duration::from_secs(8)) {
        let log = std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default();
        panic!("the preferences process exited ({exit}) instead of opening:\n{log}");
    }

    if let Some(shot) = std::env::var_os("TESSERA_LIVE_SHOT") {
        let taken = Command::new("python3")
            .args([
                "-c",
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../.github/workflows/containers/gnome-session/screencast.py"
                )),
            ])
            .arg(&shot)
            .status()
            .unwrap();
        assert!(taken.success(), "screencast.py failed");
        assert!(
            std::fs::metadata(&shot)
                .map(|m| m.len() > 0)
                .unwrap_or(false),
            "no frame was saved"
        );
    }
}

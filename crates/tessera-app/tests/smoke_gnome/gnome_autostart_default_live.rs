// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `tessera` binary on a real GNOME session with a private, empty config home: the
//! first run turns start at login on through the platform provider (no fixture), and an entry
//! the user then turns off stays off at the next start. The `gnome-wayland` live session runs
//! `<this test binary>`; outside that profile the test reports UNRUN.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

#[allow(unused_imports)]
use crate::common;
use crate::live_harness;
use common::test_env;
use live_harness::{Controller, tessera};

/// Whether the session's systemd user unit starts at login, as `tessera service status --json`
/// reports it. On GNOME the unit is what starts Tessera: the XDG autostart entry is only for
/// Xfce (`OnlyShowIn=XFCE`).
fn enabled(config: &Path) -> bool {
    let out = tessera(
        env!("CARGO_BIN_EXE_tessera"),
        env!("CARGO_TARGET_TMPDIR"),
        config,
    )
    .args(["service", "status", "--json"])
    .output()
    .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let json: serde_json::Value = serde_json::from_str(text.trim())
        .unwrap_or_else(|error| panic!("service status --json: {error}: {text}"));
    json["enabled"] == "enabled"
}

/// The window's stderr goes to a file beside the configuration, so a failure can show it.
fn log_of(config: &Path) -> PathBuf {
    config.with_file_name("app.log")
}

fn window(config: &Path) -> Controller {
    let log = std::fs::File::create(log_of(config)).expect("the log file is created");
    Controller(
        tessera(
            env!("CARGO_BIN_EXE_tessera"),
            env!("CARGO_TARGET_TMPDIR"),
            config,
        )
        .args(["--preferences", "--log"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()
        .expect("the tessera binary starts"),
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_first_run_turns_start_at_login_on_and_a_turned_off_entry_stays_off() {
    if !test_env::require_profile("gnome_autostart_default_live", &["gnome-wayland"]) {
        return;
    }
    let dir = std::env::temp_dir().join(format!("tessera-gnome-autostart-{}", std::process::id()));
    let config = dir.join("config");
    std::fs::create_dir_all(&config).unwrap();

    // The systemd user unit belongs to the session's user, not to the private config home, and
    // an earlier test may have left it enabled: the first run only turns on what is off.
    // A session without the unit installed refuses (`Unit tessera.service does not exist`),
    // which is already the off state this test needs, so the answer is not asserted.
    let _ = tessera(
        env!("CARGO_BIN_EXE_tessera"),
        env!("CARGO_TARGET_TMPDIR"),
        &config,
    )
    .args(["service", "disable"])
    .output()
    .unwrap();
    assert!(!enabled(&config), "nothing launches at login yet");

    {
        let _first = window(&config);
        let end = std::time::Instant::now() + Duration::from_secs(40);
        while !enabled(&config) {
            assert!(
                std::time::Instant::now() < end,
                "the first run did not turn start at login on; its log:\n{}",
                std::fs::read_to_string(log_of(&config)).unwrap_or_default()
            );
            std::thread::sleep(Duration::from_millis(500));
        }
        assert!(
            config.join("tessera/autostart-default").is_file(),
            "the first run records that it decided the default"
        );
    }

    // The user turns it off, through the provider the switch uses.
    let off = tessera(
        env!("CARGO_BIN_EXE_tessera"),
        env!("CARGO_TARGET_TMPDIR"),
        &config,
    )
    .args(["service", "disable"])
    .output()
    .unwrap();
    assert!(
        off.status.success(),
        "service disable: {}",
        String::from_utf8_lossy(&off.stderr)
    );
    assert!(!enabled(&config), "the unit is off after `service disable`");

    {
        let mut second = window(&config);
        assert!(
            second.exited_within(Duration::from_secs(10)).is_none(),
            "the window stays open"
        );
        assert!(
            !enabled(&config),
            "a start after the user turned it off must not turn it on again"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

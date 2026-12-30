// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera --debug-info` in a headless KWin Wayland session: the
//! registered KWin backend is verified: no experimental notice. Needs
//! the `kwin-wayland` live session; UNRUN otherwise.

use std::process::Command;

#[allow(unused_imports)]
use crate::common;
use common::test_env;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn debug_info_under_kwin_wayland_reports_the_kwin_backend_as_verified() {
    if !test_env::require_profile("cli_debug_info_kwin_verified", &["kwin-wayland"]) {
        return;
    }
    let wayland =
        std::env::var("WAYLAND_DISPLAY").expect("WAYLAND_DISPLAY is set by the entrypoint");

    let home = tempfile::tempdir().expect("temporary home");
    let output = Command::new(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
    )
    .arg("--debug-info")
    .env("HOME", home.path())
    .env("XDG_CONFIG_HOME", home.path().join("config"))
    .env("XDG_DATA_HOME", home.path().join("data"))
    .env("XDG_STATE_HOME", home.path().join("state"))
    .env("WAYLAND_DISPLAY", &wayland)
    .env("TESSERA_LANG", "en")
    .env_remove("RUST_LOG")
    .output()
    .expect("launch tessera");
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(output.status.success(), "{stderr}\n{stdout}");
    assert!(
        !stdout.contains("backend-status"),
        "the KWin backend is verified: {stdout}"
    );
}

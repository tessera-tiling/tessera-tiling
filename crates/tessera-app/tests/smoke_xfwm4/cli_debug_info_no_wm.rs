// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera --debug-info` on a private Xvfb with no window manager, in `pt-BR`:
//! the dump speaks the catalog language and leaks no adapter-authored
//! English. Needs the `x11-bare` live session; UNRUN otherwise.

use std::process::{Command, Stdio};

#[allow(unused_imports)]
use crate::common;
use common::test_env;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn debug_info_without_window_manager_speaks_pt_br() {
    if !test_env::require_profile("cli_debug_info_no_wm", &["x11-bare"]) {
        return;
    }
    let display = std::env::var("DISPLAY").expect("DISPLAY is set by the live-session harness");
    test_env::assert_not_user_display(&display);

    let home = tempfile::tempdir().expect("temporary home");
    let output = Command::new(tessera_app_test_support::harness::cli::cli_test_binary().to_str().expect("UTF-8 executable path"))
        .arg("--debug-info")
        .env("DISPLAY", &display)
        .env("WAYLAND_DISPLAY", "")
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path().join("config"))
        .env("XDG_DATA_HOME", home.path().join("data"))
        .env("XDG_STATE_HOME", home.path().join("state"))
        .env("TESSERA_LANG", "pt-BR")
        .env_remove("RUST_LOG")
        .stdin(Stdio::null())
        .output()
        .expect("launch tessera");
    let stdout = String::from_utf8(output.stdout).expect("utf-8 stdout");
    let stderr = String::from_utf8_lossy(&output.stderr);

    assert!(output.status.success(), "{stderr}\n{stdout}");
    assert!(stdout.contains("locale: pt-BR"), "{stdout}");
    assert!(stdout.contains("window-manager: -"), "no WM runs: {stdout}");
    let missing = tessera_i18n::Localizer::with_locale("pt-BR")
        .text(tessera_app::message_ids::DEBUG_CONFIG_MISSING);
    assert!(
        stdout.contains(&missing),
        "config status is catalog text: {stdout}"
    );
    for english in [
        "not implemented by this adapter",
        "window manager is",
        "not Xfwm4",
    ] {
        assert!(
            !stdout.contains(english),
            "English `{english}` leaked: {stdout}"
        );
        assert!(
            !stderr.contains(english),
            "English `{english}` leaked: {stderr}"
        );
    }
}

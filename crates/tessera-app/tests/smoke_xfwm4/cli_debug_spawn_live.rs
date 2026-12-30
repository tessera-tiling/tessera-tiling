// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `tessera` binary: debug subcommands, failure paths and logging.

#![allow(unused_imports)]

#[cfg(target_os = "linux")]
use crate::common::x11_session::map_titled_window;
#[cfg(target_os = "linux")]
use crate::test_env;
#[cfg(target_os = "linux")]
use serde_json::Value;
use std::process::{Command, Output};
use tessera_app::message_ids;
use tessera_i18n::Localizer;

fn tessera(args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
    );
    command
        .args(args)
        .env_remove("RUST_LOG")
        .env(
            "XDG_STATE_HOME",
            concat!(env!("CARGO_TARGET_TMPDIR"), "/state"),
        )
        .env("TESSERA_LANG", "en");
    for (key, value) in envs {
        command.env(key, value);
    }
    command.output().expect("run the tessera binary")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[cfg(target_os = "linux")]
/// The display exported by the x11 test profile.
fn x11_display() -> String {
    std::env::var("DISPLAY").expect("DISPLAY must be set by the live-session harness")
}

/// Maps a titled window that a live window manager manages. Under `x11-bare` there is no
/// manager by design: the test prints `UNRUN` and the caller returns (skipped is not passed).
/// Any other profile that fails to manage the window is a real failure.
#[cfg(target_os = "linux")]
fn managed_titled_window(
    display: &str,
    title: &str,
) -> Option<crate::common::x11_session::TitledWindow> {
    let window = map_titled_window(display, title);
    if window.is_none() {
        let profile = std::env::var("TESSERA_TEST_ENV").unwrap_or_default();
        assert!(
            profile.starts_with("x11-bare:"),
            "the titled window must be managed"
        );
        test_env::skip(
            "cli_debug",
            "needs a live window manager (the x11 live session), not x11-bare",
        );
    }
    window
}

#[cfg(target_os = "linux")]
/// Points a binary at the given display, with no Wayland compositor.
fn isolated_env(display: &str) -> [(&str, &str); 2] {
    [("DISPLAY", display), ("WAYLAND_DISPLAY", "")]
}

#[cfg(target_os = "linux")]
/// Fails when the window title reaches either stream of a debug run.
fn assert_no_secret(output: &Output, secret: &str) {
    assert!(
        !String::from_utf8_lossy(&output.stdout).contains(secret),
        "stdout leaks the window title"
    );
    assert!(
        !stderr(output).contains(secret),
        "stderr leaks the window title"
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs x11: the titled window must be managed by a live window manager"]
fn binary_debug_windows_prints_json_and_honours_redaction() {
    const SECRET: &str = "tessera-secret-title-7f3a";
    let display = x11_display();
    let env = isolated_env(&display);
    let Some(_window) = managed_titled_window(&display, SECRET) else {
        return;
    };

    let redacted = tessera(
        &[
            "debug",
            "windows",
            "--include-unmanaged",
            "--redact-window-titles",
            "--json",
        ],
        &env,
    );
    assert!(redacted.status.success(), "{}", stderr(&redacted));
    assert!(
        redacted.stderr.is_empty(),
        "JSON diagnostics belong on stderr only when enabled"
    );
    assert_no_secret(&redacted, SECRET);
    let value: Value = serde_json::from_slice(&redacted.stdout).expect("JSON on stdout");
    let windows = value
        .as_array()
        .expect("debug windows JSON must be an array");
    assert!(!windows.is_empty(), "the mapped window must be listed");
    for window in windows {
        assert_eq!(window["title"], "<redacted>");
        assert!(window["id"].is_u64());
        assert!(window["frame"]["width"].as_u64().unwrap() > 0);
    }

    let shown = tessera(&["debug", "windows", "--json"], &env);
    assert!(shown.status.success(), "{}", stderr(&shown));
    assert!(
        shown.stderr.is_empty(),
        "JSON diagnostics belong on stderr only when enabled"
    );
    let managed: Value = serde_json::from_slice(&shown.stdout).expect("JSON on stdout");
    let managed = managed
        .as_array()
        .expect("debug windows JSON must be an array");
    assert!(!managed.is_empty(), "the managed window must be listed");
    assert!(managed.len() <= windows.len());
    assert!(managed.iter().all(|window| window["is_managed"] == true));
    assert!(
        managed.iter().any(|window| window["title"] == SECRET),
        "without the flag the real title is shown, so the redaction test is meaningful"
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs x11: the titled window must be managed and listed on a live display"]
fn binary_debug_apps_and_debug_info_dump_the_session() {
    const SECRET: &str = "tessera-secret-title-7f3a";
    let display = x11_display();
    let env = isolated_env(&display);
    let Some(_window) = managed_titled_window(&display, SECRET) else {
        return;
    };

    let apps = tessera(&["debug", "apps", "--include-unmanaged", "--json"], &env);
    assert!(apps.status.success(), "{}", stderr(&apps));
    assert!(
        apps.stderr.is_empty(),
        "JSON diagnostics belong on stderr only when enabled"
    );
    assert_no_secret(&apps, SECRET);
    let apps: Value = serde_json::from_slice(&apps.stdout).expect("JSON on stdout");
    let apps = apps.as_array().expect("debug apps JSON must be an array");
    assert!(
        !apps.is_empty(),
        "the mapped window must be listed as an app"
    );
    for app in apps {
        assert_eq!(
            app["window_count"].as_u64().unwrap() as usize,
            app["windows"].as_array().unwrap().len()
        );
    }

    let table = tessera(&["debug", "apps"], &env);
    assert!(table.status.success(), "{}", stderr(&table));
    assert_no_secret(&table, SECRET);
    assert!(String::from_utf8_lossy(&table.stdout).starts_with("APP"));

    let info = tessera(&["--debug-info", "--include-apps", "--json"], &env);
    assert!(info.status.success(), "{}", stderr(&info));
    assert!(
        info.stderr.is_empty(),
        "JSON diagnostics belong on stderr only when enabled"
    );
    assert_no_secret(&info, SECRET);
    let info: Value = serde_json::from_slice(&info.stdout).expect("JSON on stdout");
    assert!(info.is_object(), "debug info JSON must be an object");
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
    assert!(info["desktops"]["count"].as_u64().unwrap() >= 1);
    assert!(info["monitors"].is_array() && info["windows"].is_array());
    assert!(info["apps"].is_array());
    let windows = info["windows"].as_array().unwrap();
    assert!(!windows.is_empty(), "the mapped window must be dumped");
    assert!(
        windows.iter().all(|window| window["title"] == "<redacted>"),
        "--debug-info must never print window titles"
    );

    let text = tessera(&["--debug-info"], &env);
    assert!(text.status.success(), "{}", stderr(&text));
    assert_no_secret(&text, SECRET);
    let text = String::from_utf8_lossy(&text.stdout).into_owned();
    assert!(text.starts_with("tessera: "), "{text}");
    assert!(text.contains("\nmonitors: "), "{text}");
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs x11-bare: the debug CLI connects to a live X display"]
fn log_flag_enables_debug_output_on_stderr_only() {
    let display = x11_display();
    let env = isolated_env(&display);
    let quiet = tessera(&["debug", "apps", "--json"], &env);
    let loud = tessera(&["--log", "debug", "apps", "--json"], &env);
    assert!(quiet.status.success() && loud.status.success());
    assert!(!stderr(&quiet).contains("command line parsed"));
    assert!(stderr(&loud).contains("command line parsed"));
    assert_eq!(quiet.stdout, loud.stdout, "logging must not touch stdout");

    // RUST_LOG still wins over the --log default.
    let mut silenced_env = env.to_vec();
    silenced_env.push(("RUST_LOG", "error"));
    let silenced = tessera(&["--log", "debug", "apps", "--json"], &silenced_env);
    assert!(!stderr(&silenced).contains("command line parsed"));
}

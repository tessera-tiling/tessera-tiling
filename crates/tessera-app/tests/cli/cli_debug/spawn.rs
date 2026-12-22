// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `tessera` binary: debug subcommands, failure paths and logging.

#![allow(unused_imports)]

#[cfg(target_os = "linux")]
use serde_json::Value;
use std::process::{Command, Output};
use tessera_app::message_ids;
use tessera_i18n::Localizer;

fn tessera(args: &[&str], envs: &[(&str, &str)]) -> Output {
    let mut command = Command::new(tessera_app_test_support::harness::cli::cli_test_binary());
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

#[test]
fn binary_rejects_bad_arguments_with_a_localized_message_and_failure_status() {
    for locale in tessera_i18n::shipped_locales() {
        let output = tessera(&["debug", "bogus"], &[("TESSERA_LANG", locale)]);
        assert!(!output.status.success());
        let expected = Localizer::with_locale(locale).text(message_ids::USAGE);
        let text = stderr(&output);
        assert!(text.contains(&expected), "{locale}: {text}");
        assert!(text.contains("bogus"), "{locale}: {text}");
        assert!(output.stdout.is_empty());
    }
}

// Linux only: macOS (AX) and Windows (Win32) backends serve with no X server at all.
#[cfg(target_os = "linux")]
#[test]
fn binary_fails_cleanly_without_an_x_server_and_never_needs_gtk() {
    // A display that cannot exist: the headless path must fail with the
    // localized backend error, not with a GTK initialization failure. No desktop session is
    // named, so the X11 backend is the one chosen whatever session runs the test.
    let missing = [
        ("DISPLAY", ":99999"),
        ("WAYLAND_DISPLAY", ""),
        ("XDG_CURRENT_DESKTOP", ""),
        ("XDG_SESSION_TYPE", ""),
    ];
    for args in [&["debug", "windows"][..], &["debug", "apps", "--json"]] {
        let output = tessera(args, &missing);
        assert!(!output.status.success(), "{args:?}");
        let expected = Localizer::with_locale("en").text(message_ids::BACKEND);
        let text = stderr(&output);
        assert!(text.contains(&expected), "{args:?}: {text}");
        assert!(!text.to_lowercase().contains("gtk"), "{args:?}: {text}");
        assert!(output.stdout.is_empty(), "{args:?}");
    }
    // The dump stays whole when the backend cannot start: it succeeds and names the failed read.
    let output = tessera(&["--debug-info"], &missing);
    let text = stderr(&output);
    assert!(output.status.success(), "--debug-info: {text}");
    let dump = String::from_utf8_lossy(&output.stdout);
    assert!(dump.contains("inspection-failure: inspection:"), "{dump}");
    assert!(!text.to_lowercase().contains("gtk"), "--debug-info: {text}");
}

// The report still prints when the backend cannot start: it degrades to the failure it names.
#[cfg(target_os = "linux")]
#[test]
fn debug_info_without_an_x_server_still_prints_the_report_and_never_needs_gtk() {
    let output = tessera(
        &["--debug-info"],
        &[("DISPLAY", ":99999"), ("WAYLAND_DISPLAY", "")],
    );
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(!output.stdout.is_empty());
    let text = stderr(&output);
    assert!(!text.to_lowercase().contains("gtk"), "{text}");
}

const HOME_PROBE: &str = "TESSERA_CLI_DEBUG_HOME_PROBE";

/// Runs `body` with a `HOME` that is a fresh tempdir, whatever the ambient `HOME` is (unset,
/// `/`, non-UTF-8): the redaction reads `HOME` from the process environment, so the test
/// re-executes itself as a child with `HOME` set and `body` runs there. The parent fails if
/// the child does not report exactly one passing test.
fn under_temp_home(test: &str, body: impl FnOnce(&std::path::Path)) {
    if std::env::var_os(HOME_PROBE).is_some() {
        // The home the product reads: `HOME` on Unix, the profile folder on Windows.
        let home = tessera_app::platform::dirs()
            .expect("home directory")
            .home
            .clone();
        body(&home);
        return;
    }
    let dir = tempfile::tempdir().expect("tempdir");
    let output = Command::new(std::env::current_exe().expect("current exe"))
        .args(["--exact", test])
        .env(HOME_PROBE, "1")
        .env("HOME", dir.path())
        .output()
        .expect("run the probe");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "probe of {test} failed:\n{stdout}\n{stderr}"
    );
}

/// The config path under the redacted home, with the host separator.
fn redacted_config_path() -> String {
    let sep = std::path::MAIN_SEPARATOR;
    format!("~{sep}.config{sep}tessera{sep}tessera.yml")
}

#[test]
fn debug_info_redacts_home_in_config_path() {
    under_temp_home(
        "cli_debug::spawn::debug_info_redacts_home_in_config_path",
        |home| {
            let mut rep = crate::cli_debug::report::report(false);
            rep.config_path = Some(home.join(".config").join("tessera").join("tessera.yml"));
            let redacted = redacted_config_path();
            let text = tessera_app::cli::debug_cli::render_debug_info(&rep, false);
            assert!(
                text.contains(&format!("config: {redacted} (loaded, 2 diagnostics)")),
                "{text}"
            );
            let json_val: serde_json::Value =
                serde_json::from_str(&tessera_app::cli::debug_cli::render_debug_info(&rep, true))
                    .unwrap();
            assert_eq!(json_val["config"]["path"], redacted.as_str());
        },
    );
}

#[test]
fn debug_info_redacts_home_in_invalid_config_error() {
    under_temp_home(
        "cli_debug::spawn::debug_info_redacts_home_in_invalid_config_error",
        |home| {
            let home_text = home.to_str().expect("tempdir is valid UTF-8");
            let config = home.join(".config").join("tessera").join("tessera.yml");
            let redacted = redacted_config_path();
            let mut rep = crate::cli_debug::report::report(false);
            rep.config_path = Some(config.clone());
            rep.config_status = tessera_app::cli::debug_cli::ConfigStatus::Invalid(format!(
                "the configuration file is not valid YAML: {}: error: bad",
                config.display()
            ));
            for json in [false, true] {
                let out = tessera_app::cli::debug_cli::render_debug_info(&rep, json);
                // JSON escapes the Windows separator, so look for the text as it is written.
                let seen = |text: &str| {
                    if json {
                        serde_json::to_string(text)
                            .unwrap()
                            .trim_matches('"')
                            .to_owned()
                    } else {
                        text.to_owned()
                    }
                };
                assert!(!out.contains(&seen(home_text)), "json={json}: {out}");
                assert!(out.contains(&seen(&redacted)), "json={json}: {out}");
            }
        },
    );
}

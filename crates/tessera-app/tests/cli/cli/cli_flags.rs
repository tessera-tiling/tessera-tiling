// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for CLI flags (--version, --replace) under virtual display
//! and isolated XDG_CONFIG_HOME.

use std::fs;
use std::path::Path;
use std::process::Command;

use tessera_app::{message_ids, parse_args};
use tessera_i18n::Localizer;

use tessera_app_test_support::harness::cli;

/// The isolated binary under a virtual display.
fn command_on_virtual_display(temp_dir: &Path, locale: &str) -> Command {
    let mut cmd = cli::isolated_command(
        tessera_app_test_support::harness::cli::cli_test_binary(),
        locale,
        temp_dir,
    );
    cmd.env("DISPLAY", ":167");
    cmd
}

#[test]
fn test_version_flag_prints_cargo_version_in_isolated_xdg_config_home() {
    let temp = tempfile::tempdir().expect("create isolated directory");
    let config_dir = temp.path().join("config");

    for flag in ["--version", "-V"] {
        let output = command_on_virtual_display(temp.path(), "en")
            .arg(flag)
            .output()
            .expect("launch tessera binary");

        assert!(
            output.status.success(),
            "{flag} must exit successfully with code 0"
        );
        assert_eq!(
            String::from_utf8(output.stdout).expect("valid utf-8 stdout"),
            format!("{}\n", env!("CARGO_PKG_VERSION")),
            "stdout must match CARGO_PKG_VERSION"
        );
        assert!(
            output.stderr.is_empty(),
            "stderr must be empty on {flag}, got: {:?}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    // --version must not create config or state directories
    assert!(
        !config_dir.exists(),
        "running --version must not create config directories"
    );
}

#[test]
fn test_version_flag_answers_before_config_read_and_ignores_malformed_config() {
    let temp = tempfile::tempdir().expect("create isolated directory");
    let config_dir = temp.path().join("config/tessera");
    fs::create_dir_all(&config_dir).expect("create config directory");
    fs::write(config_dir.join("tessera.yml"), "malformed: [unclosed")
        .expect("write malformed config");

    let output = command_on_virtual_display(temp.path(), "pt-BR")
        .arg("--version")
        .output()
        .expect("launch tessera binary");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).expect("valid utf-8 stdout"),
        format!("{}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn test_replace_flag_rejected_with_usage_error_in_isolated_environment() {
    for (locale, expected_msg) in [
        ("en", "the command-line arguments are invalid: --replace"),
        (
            "pt-BR",
            "os argumentos da linha de comando são inválidos: --replace",
        ),
    ] {
        let temp = tempfile::tempdir().expect("create isolated directory");
        let output = command_on_virtual_display(temp.path(), locale)
            .arg("--replace")
            .output()
            .expect("launch tessera binary");

        assert_eq!(
            output.status.code(),
            Some(1),
            "--replace must exit with status code 1"
        );
        assert!(
            output.stdout.is_empty(),
            "stdout must be empty on --replace rejection"
        );

        let stderr = String::from_utf8(output.stderr).expect("valid utf-8 stderr");
        let localized_base = Localizer::with_locale(locale).text(message_ids::USAGE);
        assert!(
            stderr.contains(&localized_base),
            "stderr must contain localized USAGE message for {locale}: {stderr}"
        );
        assert!(
            stderr.contains(expected_msg),
            "stderr must contain expected text '{expected_msg}': {stderr}"
        );
        assert_eq!(
            stderr,
            format!("tessera: {localized_base}: --replace\n"),
            "stderr format must match single fatal line"
        );
        // Verification: no config files created or modified
        assert!(
            !temp.path().join("config/tessera").exists(),
            "--replace must fail fast before configuration initialization"
        );
    }
}

#[test]
fn test_replace_combined_with_other_flags_fails_fast() {
    let temp = tempfile::tempdir().expect("create isolated directory");
    for args in [
        vec!["--replace", "--verbose"],
        vec!["--verbose", "--replace"],
        vec!["--replace", "--preferences"],
        vec!["--preferences", "--replace"],
    ] {
        let output = command_on_virtual_display(temp.path(), "en")
            .args(&args)
            .output()
            .expect("launch tessera binary");

        assert_eq!(
            output.status.code(),
            Some(1),
            "tessera {} must exit with code 1",
            args.join(" ")
        );
        assert!(output.stdout.is_empty());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("--replace"),
            "stderr must identify the alien --replace flag: {stderr}"
        );
    }
}

/// An unwritable standard output is the localized one-line error every other
/// headless path gives, never a panic with exit code 101.
#[cfg(target_os = "linux")]
#[test]
fn help_and_version_report_an_unwritable_stdout_without_panicking() {
    let temp = tempfile::tempdir().expect("create isolated directory");
    let expected = Localizer::with_locale("en").text(message_ids::COMMAND);

    for flag in ["--help", "--version"] {
        let output = command_on_virtual_display(temp.path(), "en")
            .arg(flag)
            .stdout(fs::File::create("/dev/full").expect("open /dev/full"))
            .output()
            .expect("launch tessera binary");

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{flag}: {stderr}");
        assert!(!stderr.contains("panicked"), "{flag}: {stderr}");
        assert!(stderr.contains(&expected), "{flag}: {stderr}");
    }
}

#[test]
fn invalid_command_lines_fail_with_usage_naming_the_offender() {
    let cases: &[(&[&str], &str)] = &[
        (&["--bogus"], "--bogus"),
        (&["debug"], "debug"),
        (&["debug", "bogus"], "bogus"),
        (&["debug", "windows", "extra"], "extra"),
        (&["debug", "windows", "--bogus"], "--bogus"),
        (
            &["debug", "apps", "--redact-window-titles"],
            "--redact-window-titles",
        ),
        (&["debug", "windows", "--include-apps"], "--include-apps"),
        (&["debug", "windows", "--debug-info"], "--debug-info"),
        (&["debug", "windows", "--autostart"], "--autostart"),
        (&["--json", "debug", "apps"], "--json"),
        (&["--include-unmanaged"], "--include-unmanaged"),
        (&["--redact-window-titles"], "--redact-window-titles"),
        (&["--include-apps"], "--include-apps"),
        (&["--json"], "--json"),
        (&["--autostart", "--json"], "--json"),
        (
            &["--debug-info", "--include-unmanaged"],
            "--include-unmanaged",
        ),
        (
            &["--debug-info", "--redact-window-titles"],
            "--redact-window-titles",
        ),
        (
            &["--debug-info", "--autostart"],
            "--preferences/--autostart/--preferences-window",
        ),
        (&["service"], "service"),
        (&["service", "bogus"], "bogus"),
        (&["service", "status", "extra"], "extra"),
        (&["service", "status", "--bogus"], "--bogus"),
        (&["windows"], "windows"),
        (&[""], ""),
    ];
    for (args, offender) in cases {
        let error = rejected(args);
        assert_eq!(error.message_id(), message_ids::USAGE, "{args:?}");
        assert_eq!(error.detail(), Some(*offender), "{args:?}");
    }
}

#[test]
fn usage_errors_are_localized_in_every_shipped_locale() {
    let error = rejected(&["debug", "bogus"]);
    for locale in tessera_i18n::shipped_locales() {
        let rendered = error.render(&Localizer::with_locale(locale));
        let prefix = Localizer::with_locale(locale).text(message_ids::USAGE);
        assert!(rendered.starts_with(&prefix), "{locale}: {rendered}");
        assert!(rendered.contains("bogus"), "{locale}: {rendered}");
    }
}

fn rejected(args: &[&str]) -> tessera_app::AppError {
    parse_args(args.iter().copied()).expect_err(&format!("{args:?} must be rejected"))
}

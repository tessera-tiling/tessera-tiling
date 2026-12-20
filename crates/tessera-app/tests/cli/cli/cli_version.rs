// SPDX-License-Identifier: GPL-3.0-or-later
use std::process::Command;

use tessera_app::{CliMode, parse_args};

fn run_version(argument: &str) -> std::process::Output {
    Command::new(tessera_app_test_support::harness::cli::cli_test_binary())
        .arg(argument)
        .output()
        .expect("launch tessera subprocess")
}

#[test]
fn version_flag_prints_cargo_version_and_exits_successfully() {
    let output = run_version("--version");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn short_version_flag_prints_cargo_version_and_exits_successfully() {
    let output = run_version("-V");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("{}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn help_flags_print_localized_help_without_gtk() {
    for (flag, locale) in [("--help", "en"), ("-h", "pt-BR")] {
        let expected = tessera_i18n::Localizer::with_locale(locale).text("cli-help");
        let output = Command::new(tessera_app_test_support::harness::cli::cli_test_binary())
            .arg(flag)
            .env("TESSERA_LANG", locale)
            .env_remove("DISPLAY")
            .output()
            .expect("launch tessera subprocess");
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(stdout.contains(&expected), "{stdout}");
        assert!(output.stderr.is_empty());
    }
}

/// `--help` and `--version` answer before configuration is
/// read, so `language` preference never changes them; environment
/// alone picks their language.
#[test]
fn help_ignores_the_language_preference() {
    for (preference, posix, locale, other_locale) in [
        ("pt-BR", "en_US.UTF-8", "en", "pt-BR"),
        ("en", "pt_BR.UTF-8", "pt-BR", "en"),
    ] {
        let expected = tessera_i18n::Localizer::with_locale(locale).text("cli-help");
        let unexpected = tessera_i18n::Localizer::with_locale(other_locale).text("cli-help");
        let home = tempfile::tempdir().expect("temporary home");
        let config = home.path().join("config/tessera/tessera.yml");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(&config, format!("language: {preference}\n")).unwrap();

        for flag in ["--help", "--version"] {
            let output = Command::new(tessera_app_test_support::harness::cli::cli_test_binary())
                .arg(flag)
                .env("HOME", home.path())
                .env("XDG_CONFIG_HOME", home.path().join("config"))
                .env("LANG", posix)
                .env("TESSERA_SYSTEM_LANGUAGES", posix)
                .env_remove("TESSERA_LANG")
                .env_remove("LC_ALL")
                .env_remove("LC_MESSAGES")
                .env_remove("DISPLAY")
                .output()
                .expect("launch tessera subprocess");
            assert!(
                output.status.success(),
                "{flag} with language: {preference}"
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            if flag == "--help" {
                assert!(
                    stdout.contains(&expected),
                    "language: {preference}: {stdout}"
                );
                assert!(
                    !stdout.contains(&unexpected),
                    "language: {preference}: {stdout}"
                );
            } else {
                assert_eq!(stdout, format!("{}\n", env!("CARGO_PKG_VERSION")));
            }
            assert!(output.stderr.is_empty());
        }
    }
}

#[test]
fn help_and_version_exit_before_config_and_display_startup() {
    let home = tempfile::tempdir().expect("temporary home");
    let config_home = home.path().join("config");
    let config = config_home.join("tessera/tessera.yml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "invalid: [").unwrap();

    for flag in ["--help", "--version"] {
        let output = Command::new(tessera_app_test_support::harness::cli::cli_test_binary())
            .arg(flag)
            .env("HOME", home.path())
            .env("APPDATA", home.path())
            .env("XDG_CONFIG_HOME", &config_home)
            .env("TESSERA_LANG", "en")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .expect("launch tessera subprocess");

        assert!(output.status.success(), "{flag}: {:?}", output);
        let stdout = String::from_utf8(output.stdout).unwrap();
        if flag == "--help" {
            assert!(stdout.contains("Usage: tessera"), "{stdout}");
        } else {
            assert_eq!(stdout, format!("{}\n", env!("CARGO_PKG_VERSION")));
        }
        assert!(output.stderr.is_empty(), "{flag}: {:?}", output.stderr);
    }
}

/// The `service` subcommand each host fails on, with its localized message key and a detail the
/// message must carry. Linux has a real service provider, so it has no failing command.
/// macOS manages its own LaunchAgent: `start` run where there is none says so and never reaches
/// `launchctl`; other hosts have no service manager at all.
const HOST_SERVICE_FAILURE: Option<(&str, &str, &str)> = if cfg!(target_os = "linux") {
    None
} else if cfg!(target_os = "macos") {
    Some((
        "start",
        "error-service-not-installed",
        "app.tesseratiling.Tessera.plist",
    ))
} else {
    Some(("status", "error-app-platform-unsupported", ""))
};

#[test]
fn service_failure_on_this_host_is_localized_in_every_language() {
    let Some((subcommand, message_id, detail)) = HOST_SERVICE_FAILURE else {
        return;
    };
    let english = tessera_i18n::Localizer::with_locale("en").text(message_id);
    for locale in tessera_i18n::shipped_locales() {
        let home = tempfile::tempdir().expect("temporary home");
        let output = Command::new(tessera_app_test_support::harness::cli::cli_test_binary())
            .args(["service", subcommand])
            .env("TESSERA_LANG", locale)
            .env("HOME", home.path())
            .env("APPDATA", home.path())
            .env("XDG_CONFIG_HOME", home.path().join("config"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .output()
            .expect("launch tessera subprocess");

        assert!(!output.status.success(), "{locale}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        let expected = tessera_i18n::Localizer::with_locale(locale).text(message_id);
        assert!(
            stderr.starts_with(&format!("tessera: {expected}")),
            "{locale}: {stderr}"
        );
        assert!(stderr.contains(detail), "{locale}: {stderr}");
        assert!(output.stdout.is_empty(), "{locale}");
        if locale != "en" {
            assert_ne!(expected, english, "{locale} falls back to English");
        }
    }
}

#[test]
fn help_flags_parse_to_help_mode() {
    for args in [&["--help"][..], &["-h"][..]] {
        assert_eq!(parse(args).mode, CliMode::Help, "{args:?}");
    }
}

fn parse(args: &[&str]) -> tessera_app::Cli {
    parse_args(args.iter().copied()).unwrap_or_else(|error| panic!("{args:?} rejected: {error}"))
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests verifying that `--help`, `--version`, and invalid CLI flags
//! negotiate locale from the environment alone before reading configuration.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tessera_app::{CONFIG_DIRECTORY, CONFIG_FILE, message_ids};
use tessera_i18n::Localizer;

fn base_command(temp_dir: &Path) -> Command {
    let mut cmd = Command::new(tessera_app_test_support::harness::cli::cli_test_binary());
    cmd.env("HOME", temp_dir)
        .env("USERPROFILE", temp_dir)
        .env("LOCALAPPDATA", temp_dir.join("localappdata"))
        .env("APPDATA", temp_dir.join("appdata"))
        .env("XDG_CONFIG_HOME", temp_dir.join("config"))
        .env("XDG_DATA_HOME", temp_dir.join("data"))
        .env("XDG_STATE_HOME", temp_dir.join("state"))
        .env_remove("TESSERA_LANG")
        .env_remove("LC_ALL")
        .env_remove("LC_MESSAGES")
        .env_remove("LANG")
        .env_remove("LANGUAGE")
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env_remove("RUST_LOG");
    cmd
}

fn write_corrupt_configs(temp_dir: &Path) {
    let tessera_config_dir = temp_dir.join("config").join(CONFIG_DIRECTORY);
    fs::create_dir_all(&tessera_config_dir).expect("create tessera config dir");
    let corrupt_yaml = "::: corrupt yaml [\nlanguage: invalid\ntiling_enabled: [unclosed";
    fs::write(tessera_config_dir.join(CONFIG_FILE), corrupt_yaml)
        .expect("write corrupt tessera.yml");
    fs::write(tessera_config_dir.join("tessera.yaml"), corrupt_yaml)
        .expect("write corrupt tessera.yaml");
}

fn write_unreadable_directory_configs(temp_dir: &Path) {
    let tessera_config_dir = temp_dir.join("config").join(CONFIG_DIRECTORY);
    fs::create_dir_all(tessera_config_dir.join(CONFIG_FILE))
        .expect("create directory where tessera.yml file is expected");
    fs::create_dir_all(tessera_config_dir.join("tessera.yaml"))
        .expect("create directory where tessera.yaml file is expected");
}

fn assert_no_panic_markers(stderr: &str) {
    for marker in ["panicked at", "thread '", "stack backtrace:"] {
        assert!(
            !stderr.contains(marker),
            "CLI stderr must never contain panic output ({marker:?}): {stderr}"
        );
    }
}

fn assert_help_and_version_output(
    help_output: &Output,
    version_output: &Output,
    canonical_locale: &str,
    context: &str,
) {
    let expected_help = Localizer::with_locale(canonical_locale).text("cli-help");
    let other_locale = if canonical_locale == "en" {
        "pt-BR"
    } else {
        "en"
    };
    let other_help = Localizer::with_locale(other_locale).text("cli-help");

    assert_eq!(
        help_output.status.code(),
        Some(0),
        "--help must exit 0 ({context}): stderr={}",
        String::from_utf8_lossy(&help_output.stderr)
    );
    let help_stdout = String::from_utf8_lossy(&help_output.stdout);
    assert_eq!(
        help_stdout.trim(),
        expected_help.trim(),
        "--help stdout must match localized cli-help catalog entry ({context})"
    );
    assert_ne!(
        help_stdout.trim(),
        other_help.trim(),
        "--help stdout must differ from {other_locale} catalog ({context})"
    );
    assert!(
        help_output.stderr.is_empty(),
        "--help stderr must be empty ({context}), got: {:?}",
        String::from_utf8_lossy(&help_output.stderr)
    );

    assert_eq!(
        version_output.status.code(),
        Some(0),
        "--version must exit 0 ({context}): stderr={}",
        String::from_utf8_lossy(&version_output.stderr)
    );
    let version_stdout = String::from_utf8_lossy(&version_output.stdout);
    assert_eq!(
        version_stdout,
        format!("{}\n", env!("CARGO_PKG_VERSION")),
        "--version stdout must match CARGO_PKG_VERSION ({context})"
    );
    assert!(
        version_output.stderr.is_empty(),
        "--version stderr must be empty ({context}), got: {:?}",
        String::from_utf8_lossy(&version_output.stderr)
    );
}

#[test]
fn help_and_version_use_tessera_lang_with_corrupt_and_unreadable_config() {
    for (setup_name, setup_fn) in [
        ("corrupt-yaml", write_corrupt_configs as fn(&Path)),
        (
            "unreadable-dir-config",
            write_unreadable_directory_configs as fn(&Path),
        ),
    ] {
        let temp = tempfile::tempdir().expect("create tempdir");
        setup_fn(temp.path());

        for (env_locale, canonical_locale) in [
            ("en", "en"),
            ("pt-BR", "pt-BR"),
            ("en_US.UTF-8", "en"),
            ("pt_BR.UTF-8", "pt-BR"),
        ] {
            for (help_flag, version_flag) in [("--help", "--version"), ("-h", "-V")] {
                let help_output = base_command(temp.path())
                    .env("TESSERA_LANG", env_locale)
                    .arg(help_flag)
                    .output()
                    .expect("run tessera --help");
                let version_output = base_command(temp.path())
                    .env("TESSERA_LANG", env_locale)
                    .arg(version_flag)
                    .output()
                    .expect("run tessera --version");

                let context =
                    format!("{setup_name} TESSERA_LANG={env_locale} {help_flag}/{version_flag}");
                assert_help_and_version_output(
                    &help_output,
                    &version_output,
                    canonical_locale,
                    &context,
                );
            }
        }
    }
}

#[test]
fn help_and_version_negotiate_posix_regional_locales_before_config_load() {
    let temp = tempfile::tempdir().expect("create tempdir");
    write_corrupt_configs(temp.path());

    for env_var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        for (posix_locale, canonical_locale) in [("en_US.UTF-8", "en"), ("pt_BR.UTF-8", "pt-BR")] {
            let help_output = base_command(temp.path())
                .env(env_var, posix_locale)
                .env("TESSERA_SYSTEM_LANGUAGES", posix_locale)
                .arg("--help")
                .output()
                .expect("run tessera --help with POSIX locale");
            let version_output = base_command(temp.path())
                .env(env_var, posix_locale)
                .env("TESSERA_SYSTEM_LANGUAGES", posix_locale)
                .arg("--version")
                .output()
                .expect("run tessera --version with POSIX locale");

            let context = format!("{env_var}={posix_locale} with corrupt config");
            assert_help_and_version_output(
                &help_output,
                &version_output,
                canonical_locale,
                &context,
            );
        }
    }
}

#[test]
fn invalid_cli_flags_exit_non_zero_with_localized_diagnostic_without_panic() {
    let temp = tempfile::tempdir().expect("create tempdir");
    write_corrupt_configs(temp.path());

    let invalid_invocations: &[(&[&str], &str)] = &[
        (&["--unknown-flag"], "--unknown-flag"),
        (&["--replace"], "--replace"),
        (&["service", "--bogus-switch"], "--bogus-switch"),
        (&["debug", "--not-a-debug-flag"], "--not-a-debug-flag"),
    ];

    for (env_locale, canonical_locale, expected_prose) in [
        ("en", "en", "the command-line arguments are invalid"),
        (
            "en_US.UTF-8",
            "en",
            "the command-line arguments are invalid",
        ),
        (
            "pt-BR",
            "pt-BR",
            "os argumentos da linha de comando são inválidos",
        ),
        (
            "pt_BR.UTF-8",
            "pt-BR",
            "os argumentos da linha de comando são inválidos",
        ),
    ] {
        let localized_usage = Localizer::with_locale(canonical_locale).text(message_ids::USAGE);

        for (args, expected_offender) in invalid_invocations {
            let output = base_command(temp.path())
                .env("TESSERA_LANG", env_locale)
                .args(*args)
                .output()
                .expect("run tessera with invalid CLI arguments");

            assert!(
                !output.status.success(),
                "invalid args {args:?} must exit non-zero for {env_locale}"
            );
            assert_eq!(
                output.status.code(),
                Some(1),
                "invalid args {args:?} must exit with code 1 for {env_locale}"
            );
            assert!(
                output.stdout.is_empty(),
                "stdout must be empty on CLI error ({args:?}, {env_locale})"
            );

            let stderr = String::from_utf8(output.stderr).expect("valid UTF-8 stderr");
            assert_no_panic_markers(&stderr);

            assert!(
                stderr.contains(&localized_usage),
                "stderr must contain localized USAGE diagnostic for {env_locale}: {stderr}"
            );
            assert!(
                stderr.contains(expected_prose),
                "stderr must contain '{expected_prose}' for {env_locale}: {stderr}"
            );
            assert_eq!(
                stderr,
                format!("tessera: {localized_usage}: {expected_offender}\n"),
                "stderr must match single fatal localized CLI line for {env_locale} ({args:?})"
            );
        }
    }
}

#[rstest::rstest]
#[case::layout_suggest("layout suggest [--output <key>] [--apply]")]
#[case::config("config doctor|diff")]
#[case::run_action("do <action>")]
fn the_subcommand_is_listed_in_the_help_of_every_locale(#[case] line: &str) {
    let temp = tempfile::tempdir().expect("create tempdir");
    for locale in tessera_i18n::shipped_locales() {
        let output = base_command(temp.path())
            .env("TESSERA_LANG", locale)
            .arg("--help")
            .output()
            .expect("run tessera --help");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(line), "{locale}: {stdout}");
    }
}

/// The core build runs none of these subcommands, so its help lists none of them.
#[rstest::rstest]
#[case::mcp("mcp")]
#[case::layout_new("layout new <slug>")]
#[case::layout_check("layout check|watch <file>")]
#[case::sync_status("sync status|disable|now")]
#[case::sync_folder("sync set-folder <path>")]
#[case::sync_resolve("sync resolve <key> --take local|remote")]
#[case::license_activate("license activate <file>|-")]
#[case::license_status("license status|deactivate|remove")]
#[case::profile("profile list|status|use <name>|auto")]
#[case::session_list("session list|show <name>")]
#[case::session_save("session save|restore|delete <name>")]
#[case::session_rename("session rename <old> <new>")]
fn a_pro_subcommand_is_not_listed_in_the_core_help(#[case] line: &str) {
    let temp = tempfile::tempdir().expect("create tempdir");
    for locale in tessera_i18n::shipped_locales() {
        let output = base_command(temp.path())
            .env("TESSERA_LANG", locale)
            .arg("--help")
            .output()
            .expect("run tessera --help");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            !stdout.lines().any(|listed| listed.trim() == line),
            "{locale}: {stdout}"
        );
    }
}

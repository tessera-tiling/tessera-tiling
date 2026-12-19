// SPDX-License-Identifier: GPL-3.0-or-later
//! Exhaustive CLI startup and argument parsing tests for `tessera-app`.
//!
//! Exercises CLI argument parsing, startup mode selection, environment variable
//! locale negotiation, and configuration path resolution
//! strictly headlessly (without initializing GTK or requiring an X11 display).

use tessera_app::platform::dirs;
use tessera_app::{
    AppError, CONFIG_DIRECTORY, CONFIG_FILE, CliMode, ProcessLanguage, StartupMode, fatal_line,
    fatal_message, fatal_message_in, message_ids, parse_args, resolve_locale_from_env,
};
use tessera_i18n::{LocaleSources, resolve_locale};
use tessera_i18n::{Localizer, shipped_locales};

/// Renders an `AppError` using the catalog for `locale`.
fn render(error: &AppError, locale: &str) -> String {
    error.render(&Localizer::with_locale(locale))
}

/// The mode `parse_args` selects: the one entry the application itself uses.
fn parsed_mode<I, S>(args: I) -> Result<CliMode, AppError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    parse_args(args).map(|cli| cli.mode)
}

/// Once the configuration is read the controller speaks the configured
/// language, and a fatal error that follows it - a terminal
/// backend failure, a GTK exit code - must speak it too.
#[test]
fn a_fatal_message_speaks_the_active_language_once_it_is_set() {
    let error = AppError::with_detail(message_ids::GTK, "1");
    for locale in shipped_locales() {
        assert_eq!(
            fatal_message_in(&error, Some(locale)),
            render(&error, locale),
            "active locale {locale}"
        );
    }
    assert_ne!(
        render(&error, "en"),
        render(&error, "pt-BR"),
        "the two catalogs differ, so the test can tell them apart"
    );
}

/// Before the configuration is read there is no active language: an error
/// then, like the `TESSERA_LANG` rejection warning, follows the environment.
#[test]
fn a_fatal_message_before_the_configuration_follows_the_environment() {
    let error = AppError::with_detail(message_ids::GTK, "1");
    assert_eq!(
        fatal_message_in(&error, None),
        render(&error, resolve_locale_from_env().locale)
    );
    assert_eq!(
        fatal_message(&error, &ProcessLanguage::default()),
        fatal_message_in(&error, None)
    );
}

/// The entry owns one handle, and the fatal paths read it: after a language switch the
/// message and the stderr line speak the new language, and no other handle is affected.
#[test]
fn the_fatal_paths_speak_the_language_the_process_handle_follows() {
    let language = ProcessLanguage::default();
    let unswitched = ProcessLanguage::default();
    language.follow_switches();
    let error = AppError::with_detail(message_ids::GTK, "1");

    for locale in ["pt-BR", "en"] {
        let _ = tessera_app::switch_language(locale);
        assert_eq!(fatal_message(&error, &language), render(&error, locale));
        let line = fatal_line(&error, &language);
        assert!(line.contains(&render(&error, locale)), "{line}");
        assert_eq!(
            fatal_message(&error, &unswitched),
            render(&error, resolve_locale_from_env().locale)
        );
    }
}

#[test]
fn test_cli_helpers_execute_headlessly_without_initializing_gtk() {
    #[cfg(target_os = "linux")]
    assert!(
        !tessera_ui_gtk_toolkit::runtime_initialized(),
        "GTK must not be initialized before running headless tests"
    );

    assert_eq!(
        parsed_mode(std::iter::empty::<&str>()),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parsed_mode(["--preferences"]),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parsed_mode(["--autostart"]),
        Ok(CliMode::Gui(StartupMode::Controller))
    );

    let choice = resolve_locale(LocaleSources {
        tessera_lang: Some("pt_BR.UTF-8"),
        language: None,
        system: &[
            "en_US.UTF-8".into(),
            "en_US.UTF-8".into(),
            "en_US.UTF-8".into(),
        ],
    });
    assert_eq!(choice.locale, "pt-BR");

    let resolved = dirs()
        .and_then(|dirs| dirs.config_file())
        .expect("config path resolves from environment");
    assert!(resolved.is_absolute());
    assert_eq!(
        resolved.file_name().and_then(|f| f.to_str()),
        Some(CONFIG_FILE)
    );
    // The XDG rules keep the configuration in the `tessera` directory; macOS
    // uses `~/Library/Application Support/Tessera`; Windows falls back to the
    // native `%APPDATA%\Tessera` directory when no legacy file exists, so both
    // directory names are the Windows contract.
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(
        resolved
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|f| f.to_str()),
        Some(CONFIG_DIRECTORY)
    );
    #[cfg(target_os = "macos")]
    assert_eq!(
        resolved
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|f| f.to_str()),
        Some("Tessera")
    );
    #[cfg(windows)]
    assert!(matches!(
        resolved
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|f| f.to_str()),
        Some(CONFIG_DIRECTORY) | Some("Tessera")
    ));

    #[cfg(target_os = "linux")]
    assert!(
        !tessera_ui_gtk_toolkit::runtime_initialized(),
        "Startup and CLI helpers must never initialize GTK or start an event loop"
    );
}

#[test]
fn test_startup_mode_default_is_preferences() {
    // When invoked without arguments (e.g. from app launcher), defaults to Preferences.
    assert_eq!(
        parsed_mode(std::iter::empty::<&str>()),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parsed_mode(Vec::<String>::new()),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parsed_mode(&[] as &[&str]),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
}

#[test]
fn test_startup_mode_parses_explicit_preferences_flag() {
    assert_eq!(
        parsed_mode(["--preferences"]),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parsed_mode(vec!["--preferences".to_string()]),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parsed_mode(&["--preferences"] as &[&str]),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
}

#[test]
fn test_startup_mode_parses_explicit_autostart_flag_as_daemon_or_controller() {
    assert_eq!(
        parsed_mode(["--autostart"]),
        Ok(CliMode::Gui(StartupMode::Controller))
    );
    assert_eq!(
        parsed_mode(vec!["--autostart".to_string()]),
        Ok(CliMode::Gui(StartupMode::Controller))
    );
    assert_eq!(
        parsed_mode(&["--autostart"] as &[&str]),
        Ok(CliMode::Gui(StartupMode::Controller))
    );
}

#[test]
fn test_startup_mode_subsequent_flags_override_preceding_flags() {
    // Order matters: the last valid mode flag specified determines startup mode
    assert_eq!(
        parsed_mode(["--preferences", "--autostart"]),
        Ok(CliMode::Gui(StartupMode::Controller))
    );
    assert_eq!(
        parsed_mode(["--autostart", "--preferences"]),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parsed_mode(["--preferences", "--preferences"]),
        Ok(CliMode::Gui(StartupMode::Preferences))
    );
    assert_eq!(
        parsed_mode(["--autostart", "--autostart"]),
        Ok(CliMode::Gui(StartupMode::Controller))
    );
    assert_eq!(
        parsed_mode(["--autostart", "--preferences", "--autostart"]),
        Ok(CliMode::Gui(StartupMode::Controller))
    );
}

#[test]
fn test_startup_mode_rejects_common_unsupported_flags() {
    let unsupported_flags = [
        "-p", "-a", "-d", "--daemon", "--config", "-c", "--debug", "--quiet", "--run", "--all",
    ];

    for flag in unsupported_flags {
        let err = parse_args([flag]).expect_err(&format!("expected flag {flag} to be rejected"));

        assert_eq!(
            err.message_id(),
            message_ids::USAGE,
            "error for {flag} must be USAGE"
        );
        assert_eq!(
            err.detail(),
            Some(flag),
            "error detail must retain rejected flag {flag}"
        );

        for locale in shipped_locales() {
            let rendered = render(&err, locale);
            let localizer = Localizer::with_locale(locale);
            let expected_prefix = localizer.text(message_ids::USAGE);

            assert!(
                rendered.starts_with(&expected_prefix),
                "rendered error in {locale} should start with USAGE message"
            );
            assert!(
                rendered.contains(flag),
                "rendered error in {locale} must contain offending flag {flag}"
            );
        }

        let fatal = fatal_message(&err, &ProcessLanguage::default());
        assert!(
            fatal.contains(flag),
            "fatal_message must contain offending flag {flag}"
        );
    }
}

#[test]
fn test_startup_mode_rejects_malformed_arguments_and_positional_tokens() {
    let invalid_tokens = [
        "",
        "   ",
        "\t",
        "preferences",
        "autostart",
        "controller",
        "tessera.yml",
        "start",
        "run",
        "true",
        "false",
        "--preferences=true",
        "--autostart=false",
        "--preferences=false",
        "--autostart=1",
        "--config=/tmp/test.yml",
        "---preferences",
        "-preferences",
        "--autostart-controller",
        "--preferences ",
        " --preferences",
        "--autostart\0",
        "-",
        "/",
        "/preferences",
        "-?",
    ];

    for token in invalid_tokens {
        let err =
            parse_args([token]).expect_err(&format!("expected token {token:?} to be rejected"));

        assert_eq!(err.message_id(), message_ids::USAGE);
        assert!(
            err.detail().is_some(),
            "the CLI parser should retain an actionable detail for {token:?}"
        );
    }
}

#[test]
fn test_startup_mode_fails_fast_on_first_invalid_token_in_sequence() {
    let err1 = parse_args(["--invalid", "--preferences"])
        .expect_err("should reject invalid argument at start");
    assert_eq!(err1.detail(), Some("--invalid"));

    let err2 = parse_args(["--preferences", "--invalid"])
        .expect_err("should reject invalid argument after valid flag");
    assert_eq!(err2.detail(), Some("--invalid"));

    let err3 = parse_args(["--autostart", "--unknown", "--preferences"])
        .expect_err("should reject invalid argument in middle");
    assert_eq!(err3.detail(), Some("--unknown"));

    let err4 = parse_args(["first_bad", "second_bad"])
        .expect_err("should reject on first invalid token encountered");
    assert_eq!(err4.detail(), Some("first_bad"));
}

#[test]
fn test_resolve_locale_explicit_override_precedence_over_posix() {
    // TESSERA_LANG takes precedence over LC_ALL, LC_MESSAGES, and LANG
    let cases = [
        ("pt_BR", Some("en_US.UTF-8"), "pt-BR"),
        ("pt_BR.UTF-8", Some("en_US.UTF-8"), "pt-BR"),
        ("pt_BR.UTF-8@euro", Some("en_US.UTF-8"), "pt-BR"),
        ("pt-BR", Some("en_US.UTF-8"), "pt-BR"),
        ("pt", Some("en_US.UTF-8"), "pt-BR"),
        ("pt_PT", Some("en_US.UTF-8"), "pt-BR"),
        ("PT_br.utf8", Some("en_US.UTF-8"), "pt-BR"),
        ("en_US", Some("pt_BR.UTF-8"), "en"),
        ("en_US.UTF-8", Some("pt_BR.UTF-8"), "en"),
        ("en-US", Some("pt_BR.UTF-8"), "en"),
        ("en_GB", Some("pt_BR.UTF-8"), "en"),
        ("en", Some("pt_BR.UTF-8"), "en"),
        ("EN_us", Some("pt_BR.UTF-8"), "en"),
        ("C", Some("pt_BR.UTF-8"), "en"),
        ("POSIX", Some("pt_BR.UTF-8"), "en"),
        ("posix", Some("pt_BR.UTF-8"), "en"),
        ("c", Some("pt_BR.UTF-8"), "en"),
        ("fr_FR.UTF-8", Some("pt_BR.UTF-8"), "fr"),
        ("es-ES", Some("pt_BR.UTF-8"), "es"),
        ("de_DE@euro", Some("pt_BR.UTF-8"), "de"),
        ("it_IT", Some("pt_BR.UTF-8"), "it"),
        ("ru_RU.UTF-8", Some("pt_BR.UTF-8"), "ru"),
        ("zh_CN", Some("pt_BR.UTF-8"), "zh-CN"),
        ("ja_JP.SJIS", Some("pt_BR.UTF-8"), "ja"),
        ("ko_KR.UTF-8", Some("pt_BR.UTF-8"), "ko"),
    ];

    for (tessera_lang, posix_lang, expected_locale) in cases {
        let choice = resolve_locale(LocaleSources {
            tessera_lang: Some(tessera_lang),
            language: None,
            system: &posix_lang
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        });
        assert_eq!(
            choice.locale, expected_locale,
            "TESSERA_LANG={tessera_lang} with posix={posix_lang:?}"
        );
        assert_eq!(
            choice.rejected_override, None,
            "valid override should not be rejected: {tessera_lang}"
        );
    }
}

#[test]
fn test_resolve_locale_unsupported_override_records_rejection_and_forces_english() {
    // `xx` is unassigned in ISO 639-1, so no catalog will ever ship it.
    let unsupported_overrides = [
        "xx_XX.UTF-8",
        "xx_XX",
        "xx-XX",
        "xx_XX@euro",
        "xx_XX.SJIS",
        "xx",
        "unsupported",
        "  xx_XX  ",
    ];

    for raw in unsupported_overrides {
        // Even when the POSIX environment specifies pt_BR, an unsupported TESSERA_LANG
        // override must reject and fall back to English, preserving the rejected string.
        let choice = resolve_locale(LocaleSources {
            tessera_lang: Some(raw),
            language: None,
            system: &[
                "pt_BR.UTF-8".into(),
                "pt_BR.UTF-8".into(),
                "pt_BR.UTF-8".into(),
            ],
        });

        assert_eq!(
            choice.locale, "en",
            "unsupported override {raw:?} must fall back to English"
        );
        assert_eq!(
            choice.rejected_override.as_deref(),
            Some(raw.trim()),
            "rejected override should be recorded for {raw:?}"
        );
    }
}

#[test]
fn test_resolve_locale_blank_override_defers_to_posix_precedence() {
    let blanks = [None, Some(""), Some("   "), Some("\t\n")];

    for blank in blanks {
        // LC_ALL wins over LC_MESSAGES and LANG
        let choice1 = resolve_locale(LocaleSources {
            tessera_lang: blank,
            language: None,
            system: &[
                "pt_BR.UTF-8".into(),
                "en_US.UTF-8".into(),
                "en_US.UTF-8".into(),
            ],
        });
        assert_eq!(choice1.locale, "pt-BR");
        assert_eq!(choice1.rejected_override, None);

        // LC_MESSAGES wins when LC_ALL is None
        let choice2 = resolve_locale(LocaleSources {
            tessera_lang: blank,
            language: None,
            system: &["pt_BR.UTF-8".into(), "en_US.UTF-8".into()],
        });
        assert_eq!(choice2.locale, "pt-BR");
        assert_eq!(choice2.rejected_override, None);

        // LANG is used when LC_ALL and LC_MESSAGES are None
        let choice3 = resolve_locale(LocaleSources {
            tessera_lang: blank,
            language: None,
            system: &["pt_BR.UTF-8".into()],
        });
        assert_eq!(choice3.locale, "pt-BR");
        assert_eq!(choice3.rejected_override, None);

        // All None falls back to English
        let choice4 = resolve_locale(LocaleSources {
            tessera_lang: blank,
            language: None,
            system: &[],
        });
        assert_eq!(choice4.locale, "en");
        assert_eq!(choice4.rejected_override, None);

        // Unsupported POSIX falls back to English without rejected_override
        let choice5 = resolve_locale(LocaleSources {
            tessera_lang: blank,
            language: None,
            system: &[
                "xx_XX.UTF-8".into(),
                "xx_XX.UTF-8".into(),
                "xx_XX.UTF-8".into(),
            ],
        });
        assert_eq!(choice5.locale, "en");
        assert_eq!(choice5.rejected_override, None);
    }
}

#[test]
fn test_config_constants_and_env_resolution() {
    assert_eq!(CONFIG_DIRECTORY, "tessera");
    assert_eq!(CONFIG_FILE, "tessera.yml");

    // platform::dirs().config_file() is the single production entry point
    let path = dirs()
        .and_then(|dirs| dirs.config_file())
        .expect("cargo test runs with HOME (APPDATA on Windows)");
    assert!(path.is_absolute());
    assert_eq!(
        path.file_name().and_then(|f| f.to_str()),
        Some("tessera.yml")
    );
    // The XDG rules keep the configuration in the `tessera` directory; macOS
    // uses `~/Library/Application Support/Tessera`; on Windows the native
    // `%APPDATA%\Tessera` directory is the fallback when no legacy file exists.
    #[cfg(all(unix, not(target_os = "macos")))]
    assert_eq!(
        path.parent()
            .and_then(|p| p.file_name())
            .and_then(|f| f.to_str()),
        Some("tessera")
    );
    #[cfg(target_os = "macos")]
    assert_eq!(
        path.parent()
            .and_then(|p| p.file_name())
            .and_then(|f| f.to_str()),
        Some("Tessera")
    );
    #[cfg(windows)]
    assert!(matches!(
        path.parent()
            .and_then(|p| p.file_name())
            .and_then(|f| f.to_str()),
        Some("tessera") | Some("Tessera")
    ));
}

#[test]
fn test_cli_spec_and_parse_args_alignment() {
    // Top-level / GUI flags
    assert_eq!(
        parse_args(["--preferences"]).unwrap(),
        CliMode::Gui(StartupMode::Preferences)
    );
    assert_eq!(
        parse_args(["--autostart"]).unwrap(),
        CliMode::Gui(StartupMode::Controller)
    );
    assert_eq!(
        parse_args(["--debug-info"]).unwrap(),
        CliMode::DebugInfo {
            include_apps: false
        }
    );
    assert_eq!(
        parse_args(["--debug-info", "--include-apps"]).unwrap(),
        CliMode::DebugInfo { include_apps: true }
    );
    assert_eq!(parse_args(["-h"]).unwrap(), CliMode::Help);
    assert_eq!(parse_args(["--help"]).unwrap(), CliMode::Help);

    assert!(
        parse_args(["--log", "--autostart"])
            .unwrap()
            .is_log_enabled()
    );
    assert!(parse_args(["-v", "--autostart"]).unwrap().is_log_enabled());
    assert!(
        parse_args(["--verbose", "--autostart"])
            .unwrap()
            .is_log_enabled()
    );

    // Service commands accepted by clap
    for &cmd in &[
        "install",
        "uninstall",
        "status",
        "start",
        "stop",
        "enable",
        "disable",
        "reload",
        "restart",
    ] {
        let parsed = parse_args(["service", cmd])
            .unwrap_or_else(|e| panic!("service command {cmd} must parse: {e}"));
        assert!(matches!(parsed.mode, CliMode::Service(_)));
        let json_parsed = parse_args(["service", cmd, "--json"])
            .unwrap_or_else(|e| panic!("service {cmd} --json must parse: {e}"));
        assert!(json_parsed.is_json());
    }

    // Debug commands accepted by clap
    assert_eq!(
        parse_args(["debug", "windows"]).unwrap(),
        CliMode::DebugWindows {
            include_unmanaged: false,
            redact_titles: false
        }
    );
    assert_eq!(
        parse_args(["debug", "apps"]).unwrap(),
        CliMode::DebugApps {
            include_unmanaged: false
        }
    );

    // Windows flags
    assert_eq!(
        parse_args(["debug", "windows", "--redact-window-titles"]).unwrap(),
        CliMode::DebugWindows {
            include_unmanaged: false,
            redact_titles: true
        }
    );
    assert_eq!(
        parse_args(["debug", "windows", "--include-unmanaged"]).unwrap(),
        CliMode::DebugWindows {
            include_unmanaged: true,
            redact_titles: false
        }
    );
    assert_eq!(
        parse_args([
            "debug",
            "windows",
            "--redact-window-titles",
            "--include-unmanaged",
            "--json"
        ])
        .unwrap(),
        CliMode::DebugWindows {
            include_unmanaged: true,
            redact_titles: true
        }
    );

    // Apps flags
    assert_eq!(
        parse_args(["debug", "apps", "--include-unmanaged", "--json"]).unwrap(),
        CliMode::DebugApps {
            include_unmanaged: true
        }
    );

    // Rejected combinations
    let err1 = parse_args(["debug", "apps", "--redact-window-titles"])
        .expect_err("--redact-window-titles must be rejected on debug apps");
    assert_eq!(err1.message_id(), message_ids::USAGE);
    assert_eq!(err1.detail(), Some("--redact-window-titles"));

    let err2 = parse_args(["debug", "windows", "--include-apps"])
        .expect_err("--include-apps must be rejected on debug windows");
    assert_eq!(err2.message_id(), message_ids::USAGE);
    assert_eq!(err2.detail(), Some("--include-apps"));

    let err3 = parse_args(["--debug-info", "--redact-window-titles"])
        .expect_err("--redact-window-titles must be rejected on --debug-info");
    assert_eq!(err3.message_id(), message_ids::USAGE);
    assert_eq!(err3.detail(), Some("--redact-window-titles"));
}

#[test]
fn configuration_flags_populate_overrides_and_reject_bad_values() {
    let cli = parse_args(["--tiling-disabled", "--window-max-count", "4"]).unwrap();
    assert_eq!(cli.overrides.tiling_enabled, Some(false));
    assert_eq!(cli.overrides.window_max_count, Some(4));
    assert_eq!(cli.overrides.window_margins, None);

    let margins = parse_args(["--window-margins", "--window-margin-size", "12"]).unwrap();
    assert_eq!(margins.overrides.window_margins, Some(true));
    assert_eq!(margins.overrides.window_margin_size, Some(12));

    let off = parse_args(["--no-window-margins", "--tiling-enabled"]).unwrap();
    assert_eq!(off.overrides.window_margins, Some(false));
    assert_eq!(off.overrides.tiling_enabled, Some(true));

    assert!(parse_args(["--window-max-count"]).is_err());
    assert!(parse_args(["--window-margin-size", "wide"]).is_err());
    assert!(parse_args(["--window-max-count", "--autostart"]).is_err());
}

/// The later of two opposite flags wins, like `--preferences`/`--autostart`.
#[test]
fn opposite_configuration_flags_are_last_wins() {
    let first = |args: [&str; 2]| parse_args(args).unwrap().overrides;

    assert_eq!(
        first(["--tiling-disabled", "--tiling-enabled"]).tiling_enabled,
        Some(true)
    );
    assert_eq!(
        first(["--tiling-enabled", "--tiling-disabled"]).tiling_enabled,
        Some(false)
    );
    assert_eq!(
        first(["--no-window-margins", "--window-margins"]).window_margins,
        Some(true)
    );
    assert_eq!(
        first(["--window-margins", "--no-window-margins"]).window_margins,
        Some(false)
    );
}

/// Headless modes read no configuration overrides and print no JSON they did not
/// document: a flag they would drop is a usage error naming it.
#[test]
fn headless_modes_reject_flags_they_would_ignore() {
    let modes: [&[&str]; 3] = [
        &["service", "status"],
        &["debug", "windows"],
        &["--debug-info"],
    ];
    // Every argument `OverrideFlags` declares, so a new flag is covered with no list here.
    let ignored: Vec<(String, bool)> =
        <tessera_app::cli::OverrideFlags as clap::Args>::augment_args(clap::Command::new("t"))
            .get_arguments()
            .map(|arg| {
                (
                    format!("--{}", arg.get_long().expect("override flags are long")),
                    arg.get_action().takes_values(),
                )
            })
            .collect();
    assert!(ignored.len() >= 6, "{ignored:?}");
    for mode in modes {
        for (flag, takes_value) in &ignored {
            let mut args = mode.to_vec();
            args.push(flag.as_str());
            if *takes_value {
                args.push("4");
            }
            let error = parse_args(&args).expect_err(&format!("{args:?} must be rejected"));
            assert_eq!(error.message_id(), message_ids::USAGE, "{args:?}");
            assert_eq!(error.detail(), Some(flag.as_str()), "{args:?}");
        }
    }
}

/// The command grammar lives in clap's subcommands, not a second hand-written description.
#[test]
fn cli_grammar_is_owned_by_clap_subcommands() {
    let command = <tessera_app::cli::CliArgs as clap::CommandFactory>::command();
    let verbs: Vec<&str> = command
        .find_subcommand("service")
        .expect("service subcommand")
        .get_subcommands()
        .map(clap::Command::get_name)
        .filter(|name| *name != "help")
        .collect();
    assert!(verbs.len() >= 9, "{verbs:?}");
    assert!(
        command.get_long_about().is_none(),
        "do not duplicate subcommand grammar in a manual long description"
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_app::{CliMode, ServiceCommand, StartupMode, help_message, message_ids, parse_args};

#[test]
fn test_native_unsupported_flags_rejected_with_usage_error() {
    // Tessera intentionally does not accept --config, --replace, or --silent as CLI flags.
    // Configuration is managed via standard environment / platform paths, and replace/silent
    // are alien flags from other window managers. They must fail fast with USAGE naming the token.
    let unsupported = [
        ("--config", vec!["--config", "my-config.yml"]),
        ("--replace", vec!["--replace"]),
        ("--silent", vec!["--silent"]),
        ("--daemon", vec!["--daemon"]),
        ("--quiet", vec!["--quiet"]),
        ("-c", vec!["-c", "my-config.yml"]),
        ("-p", vec!["-p"]),
        ("-a", vec!["-a"]),
    ];

    for (flag_name, args) in unsupported {
        let err = parse_args(args).expect_err(&format!("{flag_name} must be rejected"));
        assert_eq!(
            err.message_id(),
            message_ids::USAGE,
            "error for {flag_name} must be USAGE"
        );
        assert_eq!(
            err.detail(),
            Some(flag_name),
            "detail must retain offending flag {flag_name}"
        );
    }
}

#[test]
fn test_native_help_message_and_version_constants() {
    // Localized help message must render without display or GTK initialization
    let help = help_message(&tessera_app::Extensions::none());
    assert!(!help.is_empty(), "help_message must not be empty");
    assert!(
        help.contains("tessera") || help.contains("Tessera"),
        "help_message must contain program name"
    );
}

#[test]
fn test_native_mutual_exclusivity_and_conflict_rejections() {
    // 1. --preferences / --autostart cannot be combined with service commands
    let service_actions = [
        ("install", ServiceCommand::Install),
        ("status", ServiceCommand::Status),
        ("start", ServiceCommand::Start),
        ("stop", ServiceCommand::Stop),
        ("restart", ServiceCommand::Restart),
    ];

    for (cmd_name, expected_action) in service_actions {
        let plain = parse_args(["service", cmd_name]).expect("plain service command parses");
        assert_eq!(plain.mode, CliMode::Service(expected_action));

        let err_pref = parse_args(["--preferences", "service", cmd_name])
            .expect_err("--preferences with service must fail");
        assert_eq!(err_pref.message_id(), message_ids::USAGE);
        assert_eq!(
            err_pref.detail(),
            Some("--preferences/--autostart/--preferences-window")
        );

        let err_auto = parse_args(["--autostart", "service", cmd_name])
            .expect_err("--autostart with service must fail");
        assert_eq!(err_auto.message_id(), message_ids::USAGE);
        assert_eq!(
            err_auto.detail(),
            Some("--preferences/--autostart/--preferences-window")
        );
    }

    // 2. --preferences / --autostart cannot be combined with debug subcommands
    let err_debug_pref = parse_args(["--preferences", "debug", "windows"])
        .expect_err("--preferences with debug windows must fail");
    assert_eq!(err_debug_pref.message_id(), message_ids::USAGE);
    assert_eq!(
        err_debug_pref.detail(),
        Some("--preferences/--autostart/--preferences-window")
    );

    let err_debug_auto = parse_args(["--autostart", "debug", "apps"])
        .expect_err("--autostart with debug apps must fail");
    assert_eq!(err_debug_auto.message_id(), message_ids::USAGE);
    assert_eq!(
        err_debug_auto.detail(),
        Some("--preferences/--autostart/--preferences-window")
    );

    // 3. --preferences / --autostart combined with --debug-info
    let err_info_pref = parse_args(["--debug-info", "--preferences"])
        .expect_err("--debug-info with --preferences must fail");
    assert_eq!(err_info_pref.message_id(), message_ids::USAGE);
    assert_eq!(
        err_info_pref.detail(),
        Some("--preferences/--autostart/--preferences-window")
    );

    let err_info_auto = parse_args(["--debug-info", "--autostart"])
        .expect_err("--debug-info with --autostart must fail");
    assert_eq!(err_info_auto.message_id(), message_ids::USAGE);
    assert_eq!(
        err_info_auto.detail(),
        Some("--preferences/--autostart/--preferences-window")
    );

    // 4. Debug subcommands cross-flag conflicts
    let err_apps_redact = parse_args(["debug", "apps", "--redact-window-titles"])
        .expect_err("--redact-window-titles on debug apps must fail");
    assert_eq!(err_apps_redact.message_id(), message_ids::USAGE);
    assert_eq!(err_apps_redact.detail(), Some("--redact-window-titles"));

    let err_win_apps = parse_args(["debug", "windows", "--include-apps"])
        .expect_err("--include-apps on debug windows must fail");
    assert_eq!(err_win_apps.message_id(), message_ids::USAGE);
    assert_eq!(err_win_apps.detail(), Some("--include-apps"));

    let err_info_redact = parse_args(["--debug-info", "--redact-window-titles"])
        .expect_err("--redact-window-titles on --debug-info must fail");
    assert_eq!(err_info_redact.message_id(), message_ids::USAGE);
    assert_eq!(err_info_redact.detail(), Some("--redact-window-titles"));

    // 5. --json is rejected on GUI mode
    let err_gui_json = parse_args(["--json"]).expect_err("--json on GUI mode must fail");
    assert_eq!(err_gui_json.message_id(), message_ids::USAGE);
    assert_eq!(err_gui_json.detail(), Some("--json"));

    // 6. When both --preferences and --autostart are passed, later overrides earlier
    let pref_then_auto = parse_args(["--preferences", "--autostart"]).expect("override parses");
    assert_eq!(pref_then_auto.mode, CliMode::Gui(StartupMode::Controller));

    let auto_then_pref = parse_args(["--autostart", "--preferences"]).expect("override parses");
    assert_eq!(auto_then_pref.mode, CliMode::Gui(StartupMode::Preferences));
}

#[test]
fn test_preferences_and_autostart_mutual_exclusivity() {
    // Both --preferences and --autostart passed simultaneously with alien subcommands
    // produce invalid command line usage errors across all platforms.
    let alien_service_cases = [
        ["--preferences", "--autostart", "service", "status"],
        ["--autostart", "--preferences", "service", "status"],
        ["--preferences", "--autostart", "service", "start"],
        ["--autostart", "--preferences", "service", "stop"],
        ["--preferences", "--autostart", "service", "install"],
    ];

    for args in alien_service_cases {
        let err = parse_args(args).expect_err("GUI flags with service subcommand must fail");
        assert_eq!(err.message_id(), message_ids::USAGE);
        assert_eq!(
            err.detail(),
            Some("--preferences/--autostart/--preferences-window")
        );
    }

    // Both flags with debug subcommands
    let alien_debug_cases = [
        ["--preferences", "--autostart", "debug", "windows"],
        ["--autostart", "--preferences", "debug", "windows"],
        ["--preferences", "--autostart", "debug", "apps"],
        ["--autostart", "--preferences", "debug", "apps"],
    ];

    for args in alien_debug_cases {
        let err = parse_args(args).expect_err("GUI flags with debug subcommand must fail");
        assert_eq!(err.message_id(), message_ids::USAGE);
        assert_eq!(
            err.detail(),
            Some("--preferences/--autostart/--preferences-window")
        );
    }

    // After the subcommand the flag is not declared there, so clap names it.
    for args in [
        ["service", "status", "--preferences", "--autostart"],
        ["debug", "windows", "--preferences", "--autostart"],
        ["debug", "apps", "--preferences", "--autostart"],
    ] {
        let err = parse_args(args).expect_err("GUI flags after a subcommand must fail");
        assert_eq!(err.message_id(), message_ids::USAGE);
        assert_eq!(err.detail(), Some("--preferences"));
    }

    // Both flags with --debug-info
    let alien_debug_info_cases = [
        ["--preferences", "--autostart", "--debug-info"],
        ["--autostart", "--preferences", "--debug-info"],
        ["--debug-info", "--preferences", "--autostart"],
    ];

    for args in alien_debug_info_cases {
        let err = parse_args(args).expect_err("GUI flags with --debug-info must fail");
        assert_eq!(err.message_id(), message_ids::USAGE);
        assert_eq!(
            err.detail(),
            Some("--preferences/--autostart/--preferences-window")
        );
    }

    // Both flags combined with alien flags in GUI mode
    let alien_gui_flag_cases = [
        (["--preferences", "--autostart", "--json"], "--json"),
        (["--autostart", "--preferences", "--json"], "--json"),
        (
            ["--preferences", "--autostart", "--include-apps"],
            "--include-apps",
        ),
        (
            ["--autostart", "--preferences", "--include-apps"],
            "--include-apps",
        ),
        (
            ["--preferences", "--autostart", "--include-unmanaged"],
            "--include-unmanaged",
        ),
        (
            ["--autostart", "--preferences", "--include-unmanaged"],
            "--include-unmanaged",
        ),
        (
            ["--preferences", "--autostart", "--redact-window-titles"],
            "--redact-window-titles",
        ),
        (
            ["--autostart", "--preferences", "--redact-window-titles"],
            "--redact-window-titles",
        ),
    ];

    for (args, expected_offender) in alien_gui_flag_cases {
        let err = parse_args(args).expect_err("alien flags with GUI mode must fail");
        assert_eq!(err.message_id(), message_ids::USAGE);
        assert_eq!(err.detail(), Some(expected_offender));
    }

    // Both flags with orthogonal logging flags
    let logging_cases: &[&[&str]] = &[
        &["--log", "--preferences", "--autostart", "service", "status"],
        &["-v", "--autostart", "--preferences", "debug", "windows"],
        &["--verbose", "--preferences", "--autostart", "--debug-info"],
    ];
    for args in logging_cases {
        let err =
            parse_args(*args).expect_err("logging with invalid subcommand combination must fail");
        assert_eq!(err.message_id(), message_ids::USAGE);
        assert_eq!(
            err.detail(),
            Some("--preferences/--autostart/--preferences-window")
        );
    }
}

#[test]
fn test_native_invalid_arguments_and_subcommand_combinations() {
    // Unknown positional argument / subcommand
    let err_unknown = parse_args(["nonexistent-command"]).expect_err("unknown command fails");
    assert_eq!(err_unknown.message_id(), message_ids::USAGE);
    assert_eq!(err_unknown.detail(), Some("nonexistent-command"));

    // Incomplete subcommand: 'service' or 'debug' missing required action
    let err_incomplete_svc = parse_args(["service"]).expect_err("bare 'service' fails");
    assert_eq!(err_incomplete_svc.message_id(), message_ids::USAGE);

    let err_incomplete_dbg = parse_args(["debug"]).expect_err("bare 'debug' fails");
    assert_eq!(err_incomplete_dbg.message_id(), message_ids::USAGE);

    // Missing value for option taking argument
    let err_missing_val =
        parse_args(["--window-max-count"]).expect_err("missing option value fails");
    assert_eq!(err_missing_val.message_id(), message_ids::USAGE);

    // Non-numeric value for numeric option
    let err_bad_num = parse_args(["--window-max-count", "not-a-number"])
        .expect_err("non-numeric option value fails");
    assert_eq!(err_bad_num.message_id(), message_ids::USAGE);

    // Option followed by another flag instead of value
    let err_flag_as_val = parse_args(["--window-max-count", "--autostart"])
        .expect_err("flag passed where value expected fails");
    assert_eq!(err_flag_as_val.message_id(), message_ids::USAGE);
}

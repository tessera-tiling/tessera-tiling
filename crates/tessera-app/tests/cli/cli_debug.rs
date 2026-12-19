// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless diagnostics CLI: argument grammar, rendering, and the real binary.
//!
//! Parsing and rendering are exercised without GTK or an X server. The
//! subprocess tests run the built `tessera` binary. The ones that need a live X
//! server are in `smoke_xfwm4/cli_debug_spawn_live.rs`.

#[cfg(target_os = "linux")]
use tessera_app::cli::service_cli::ServiceCommand;
use tessera_app::{Cli, CliMode, StartupMode, default_log_filter, parse_args};

fn parse(args: &[&str]) -> Cli {
    parse_args(args.iter().copied()).unwrap_or_else(|error| panic!("{args:?} rejected: {error}"))
}

fn rejected(args: &[&str]) -> tessera_app::AppError {
    parse_args(args.iter().copied()).expect_err(&format!("{args:?} must be rejected"))
}

// --- grammar ---------------------------------------------------------------

#[test]
fn parse_debug_subcommands_and_flags() {
    assert_eq!(
        parse(&["--debug-info", "--include-apps"]),
        CliMode::DebugInfo { include_apps: true }
    );
    assert_eq!(
        parse(&["--debug-info"]),
        CliMode::DebugInfo {
            include_apps: false
        }
    );
    assert_eq!(
        parse(&["debug", "windows", "--redact-window-titles"]),
        CliMode::DebugWindows {
            include_unmanaged: false,
            redact_titles: true
        }
    );
    assert_eq!(
        parse(&["debug", "windows", "--include-unmanaged"]),
        CliMode::DebugWindows {
            include_unmanaged: true,
            redact_titles: false
        }
    );
    assert_eq!(
        parse(&[
            "debug",
            "windows",
            "--redact-window-titles",
            "--include-unmanaged"
        ]),
        CliMode::DebugWindows {
            include_unmanaged: true,
            redact_titles: true
        }
    );
    assert_eq!(
        parse(&["debug", "apps", "--include-unmanaged"]),
        CliMode::DebugApps {
            include_unmanaged: true
        }
    );
    assert_eq!(
        parse(&["debug", "apps"]),
        CliMode::DebugApps {
            include_unmanaged: false
        }
    );
}

#[test]
fn flags_of_a_subcommand_may_not_precede_it() {
    // The root declares no debug flag: a flag is typed where it is accepted.
    assert_eq!(
        rejected(&["--include-unmanaged", "debug", "windows"]).detail(),
        Some("--include-unmanaged")
    );
}

#[test]
fn json_applies_to_debug_modes_only() {
    for args in [
        &["debug", "windows", "--json"][..],
        &["debug", "apps", "--json"],
        &["--debug-info", "--json"],
    ] {
        assert!(parse(args).is_json(), "{args:?}");
    }
    assert!(!parse(&["debug", "apps"]).is_json());
    assert!(!parse(&["debug", "windows"]).is_json());
}

#[test]
fn gui_modes_still_parse_through_the_full_grammar() {
    assert_eq!(parse(&[]), CliMode::Gui(StartupMode::Preferences));
    assert_eq!(
        parse(&["--preferences"]),
        CliMode::Gui(StartupMode::Preferences)
    );
    assert_eq!(
        parse(&["--autostart"]),
        CliMode::Gui(StartupMode::Controller)
    );
    assert_eq!(
        parse(&["--autostart", "--preferences"]),
        CliMode::Gui(StartupMode::Preferences)
    );
}

#[test]
fn cli_accepts_log_and_verbose_flags() {
    assert!(parse(&["--log", "--autostart"]).is_log_enabled());
    assert!(parse(&["-v", "debug", "apps"]).is_log_enabled());
    assert!(parse(&["--verbose", "--debug-info"]).is_log_enabled());
    assert!(!parse(&["--autostart"]).is_log_enabled());
    assert!(!parse(&[]).is_log_enabled());
    // The switch never changes the mode.
    assert_eq!(
        parse(&["--log", "--autostart"]),
        CliMode::Gui(StartupMode::Controller)
    );
}

#[test]
fn log_filter_defaults_to_info_and_debug_with_log() {
    assert_eq!(default_log_filter(false), "info");
    assert_eq!(default_log_filter(true), "debug");
}

#[cfg(target_os = "linux")]
#[test]
fn service_subcommands_map_onto_the_service_module() {
    for (word, command) in [
        ("install", ServiceCommand::Install),
        ("uninstall", ServiceCommand::Uninstall),
        ("status", ServiceCommand::Status),
        ("start", ServiceCommand::Start),
        ("stop", ServiceCommand::Stop),
        ("enable", ServiceCommand::Enable),
        ("disable", ServiceCommand::Disable),
        ("reload", ServiceCommand::Reload),
        ("restart", ServiceCommand::Restart),
    ] {
        assert_eq!(parse(&["service", word]), CliMode::Service(command));
    }
    assert_eq!(
        parse(&["service", "status", "--log"]),
        CliMode::Service(ServiceCommand::Status)
    );
}

mod report;
mod spawn;

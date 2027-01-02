// SPDX-License-Identifier: GPL-3.0-or-later
use clap::CommandFactory;
use clap_mangen::Man;
use tessera_app::{CliMode, cli::CliArgs, parse_args};
use tessera_ui::preferences::navigation::SectionId;

#[test]
fn help_and_version_are_routed_through_the_application_modes() {
    assert_eq!(parse_args(["-h"]).unwrap().mode, CliMode::Help);
    assert_eq!(parse_args(["--help"]).unwrap().mode, CliMode::Help);
    assert_eq!(parse_args(["-V"]).unwrap().mode, CliMode::Version);
    assert_eq!(parse_args(["--version"]).unwrap().mode, CliMode::Version);
    assert!(parse_args(["--version", "--autostart"]).is_err());
}

#[test]
fn the_last_gui_mode_flag_wins_through_clap_overrides() {
    assert_eq!(
        parse_args(["--preferences", "--autostart"]).unwrap().mode,
        CliMode::Gui(tessera_app::StartupMode::Controller)
    );
    assert_eq!(
        parse_args(["--autostart", "--preferences"]).unwrap().mode,
        CliMode::Gui(tessera_app::StartupMode::Preferences)
    );
    assert_eq!(
        parse_args(["--autostart", "--autostart"]).unwrap().mode,
        CliMode::Gui(tessera_app::StartupMode::Controller)
    );
}

#[test]
fn an_unknown_flag_is_a_usage_error() {
    let error = parse_args(["--nope"]).unwrap_err();
    assert_eq!(error.message_id(), tessera_app::message_ids::USAGE);
}

/// `mcp` is a subcommand an extension contributes; the core grammar does not know it.
#[test]
fn the_core_grammar_has_no_mcp_subcommand() {
    let error = parse_args(["mcp"]).expect_err("the core build has no MCP bridge");
    assert_eq!(error.message_id(), tessera_app::message_ids::USAGE);
    assert!(CliArgs::command().find_subcommand("mcp").is_none());
}

/// Commands and groups the core grammar declares but the core build refuses; the extension
/// that runs them documents them in `cli-help`.
const REFUSED_BY_THE_CORE_BUILD: [&str; 6] = [
    "layout check",
    "layout new",
    "layout watch",
    "profile",
    "session",
    "sync",
];

/// Whether the core build refuses `command`, for example `session list`.
pub fn is_refused_by_the_core_build(command: &str) -> bool {
    REFUSED_BY_THE_CORE_BUILD.iter().any(|refused| {
        command
            .strip_prefix(refused)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// Every command the grammar declares, with each of its actions, is on a line of the English
/// `cli-help` text that starts with the command, so a new subcommand cannot ship undocumented.
#[test]
fn the_help_text_lists_every_subcommand_and_action_of_the_grammar() {
    let help = tessera_i18n::Localizer::with_locale("en").text("cli-help");
    let mut missing = Vec::new();
    for command in CliArgs::command().get_subcommands() {
        let name = command.get_name();
        if is_refused_by_the_core_build(name) {
            continue;
        }
        let lines: Vec<Vec<&str>> = help
            .lines()
            .map(|line| line.trim().split([' ', '|']).collect::<Vec<_>>())
            .filter(|words| words.first() == Some(&name))
            .collect();
        if lines.is_empty() {
            missing.push(name.to_owned());
        }
        for action in command.get_subcommands().map(clap::Command::get_name) {
            if is_refused_by_the_core_build(&format!("{name} {action}")) {
                continue;
            }
            if !lines.iter().any(|words| words.contains(&action)) {
                missing.push(format!("{name} {action}"));
            }
        }
    }
    assert!(missing.is_empty(), "cli-help lacks: {missing:?}");
}

#[test]
fn the_generated_man_page_lists_every_top_level_subcommand() {
    let mut bytes = Vec::new();
    Man::new(CliArgs::command()).render(&mut bytes).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    for command in ["service", "debug", "profile", "session"] {
        assert!(text.contains(command), "missing {command}");
    }
    assert!(
        text.contains(r"gnome\-extension"),
        "missing gnome-extension"
    );
    assert!(text.contains(r"kwin\-script"), "missing kwin-script");
}

#[test]
fn the_preferences_window_flag_is_a_mode_of_its_own_and_the_last_gui_flag_wins() {
    use tessera_app::StartupMode::{Controller, Preferences, PreferencesWindow};
    assert_eq!(
        parse_args(["--preferences-window"]).unwrap().mode,
        CliMode::Gui(PreferencesWindow(None))
    );
    assert_eq!(
        parse_args(["--autostart", "--preferences-window"])
            .unwrap()
            .mode,
        CliMode::Gui(PreferencesWindow(None))
    );
    assert_eq!(
        parse_args(["--preferences-window", "--preferences"])
            .unwrap()
            .mode,
        CliMode::Gui(Preferences)
    );
    assert_eq!(
        parse_args(["--preferences-window", "--autostart"])
            .unwrap()
            .mode,
        CliMode::Gui(Controller)
    );
    assert_eq!(
        parse_args(["--preferences-window", "--page", "shortcuts"])
            .unwrap()
            .mode,
        CliMode::Gui(PreferencesWindow(Some(SectionId::Shortcuts)))
    );
    assert!(parse_args(["--preferences-window", "--page", "nowhere"]).is_err());
    assert!(parse_args(["--page", "shortcuts"]).is_err());
    assert!(parse_args(["service", "status", "--preferences-window"]).is_err());
    assert!(parse_args(["--version", "--preferences-window"]).is_err());
}

#[test]
fn only_the_daemon_modes_claim_the_single_instance() {
    use tessera_app::StartupMode::{Controller, Preferences, PreferencesWindow};
    assert!(Controller.claims_single_instance());
    assert!(Preferences.claims_single_instance());
    assert!(!PreferencesWindow(None).claims_single_instance());
    assert!(PreferencesWindow(None).presents_preferences_on_start());
}

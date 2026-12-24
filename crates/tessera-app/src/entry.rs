// SPDX-License-Identifier: GPL-3.0-or-later
//! The `tessera` command: the whole command line parsed first, then one mode run.
//!
//! Headless subcommands (`debug ...`, `--debug-info`, `service ...`) finish here without
//! ever initializing GTK; only [`crate::CliMode::Gui`] selects a UI provider and reaches its
//! application. A failure is one localized line on standard error and a non-zero exit status.

use std::io::Write;
use std::process::ExitCode;

use crate::{AppError, CliMode, Extensions, ProcessLanguage, message_ids};

/// Runs the `tessera` executable with the features `extensions` add to the core.
pub fn run(extensions: Extensions) -> ExitCode {
    crate::platform::use_session_folders();
    let language = ProcessLanguage::default();
    match execute(&language, extensions) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", crate::fatal_line(&error, &language));
            ExitCode::from(error.exit_code())
        }
    }
}

/// Runs the `tessera-gui` executable with the features `extensions` add to the core: the GUI
/// start of `tessera`, which refuses console commands and shows a failure as a dialog.
pub fn run_gui_exe(extensions: Extensions) -> ExitCode {
    crate::platform::use_session_folders();
    let language = ProcessLanguage::default();
    match execute_gui(&language, extensions) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{}", crate::fatal_line(&error, &language));
            ExitCode::from(error.exit_code())
        }
    }
}

fn execute_gui(language: &ProcessLanguage, extensions: Extensions) -> Result<(), AppError> {
    // A refusal before the start has no `start_gui` to present it: no console to read it from.
    let (mode, overrides) = crate::start_process(std::env::args().skip(1), language)
        .and_then(|cli| crate::gui_exe_mode(cli.mode).map(|mode| (mode, cli.overrides)))
        .inspect_err(|error| {
            crate::platform::present_fatal(&crate::fatal_message(error, language), language)
        })?;
    crate::run_gui(mode, &overrides, language, extensions)
}

/// Prints one line on standard output; an unwritable stream is a localized error, not a panic.
fn print_line(text: &str) -> Result<(), AppError> {
    writeln!(std::io::stdout().lock(), "{text}")
        // io::Error has no Tessera variant to map; its text is the technical detail.
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

fn execute(language: &ProcessLanguage, extensions: Extensions) -> Result<(), AppError> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // A contributed subcommand takes the global flags before and after it, as a core one
    // does; a help request anywhere goes to the core help. `--json` belongs to the
    // subcommand's own grammar, so it stays in the arguments it receives.
    let is_global = |argument: &String| matches!(argument.as_str(), "--log" | "-v" | "--verbose");
    let at = arguments
        .iter()
        .take_while(|argument| is_global(argument) || *argument == "--json")
        .count();
    if let Some(contribution) = arguments
        .get(at)
        .and_then(|name| extensions.subcommand(name))
        && !arguments
            .iter()
            .any(|argument| matches!(argument.as_str(), "--help" | "-h" | "help"))
    {
        crate::start_logging(arguments.iter().any(is_global), language);
        let rest: Vec<String> = arguments
            .iter()
            .enumerate()
            .filter(|&(index, argument)| index != at && !is_global(argument))
            .map(|(_, argument)| argument.clone())
            .collect();
        return contribution.run(&rest, &mut std::io::stdout());
    }
    let cli = crate::start_process(arguments, language)?;

    // Only a run that opens Tessera moves files (Gui, Service); the read-only commands touch nothing.
    let json = cli.is_json();
    let platform = crate::platform::host_platform();
    match cli.mode {
        CliMode::Help => print_line(&crate::help_message(&extensions)),
        CliMode::Version => print_line(crate::VERSION),
        CliMode::Gui(mode) => crate::run_gui(mode, &cli.overrides, language, extensions),
        // systemd user units and XDG autostart exist only on Linux; elsewhere the
        // subcommand reports the localized "unsupported" error, never success.
        CliMode::Service(command) => {
            crate::platform::migrate_legacy_config()?;
            crate::platform::run_service(command, json, &mut std::io::stdout().lock())
        }
        CliMode::GnomeExtension(action) => {
            crate::platform::run_gnome_extension(action, &mut std::io::stdout().lock())
        }
        CliMode::KwinScript(action) => {
            crate::platform::run_kwin_script(action, &mut std::io::stdout().lock())
        }
        CliMode::Layout(action) => {
            crate::cli::layout_cli::run(&action, json, &mut std::io::stdout().lock())
        }
        CliMode::ConfigDoctor => {
            crate::cli::config_cli::run_doctor(json, &mut std::io::stdout().lock())
        }
        CliMode::ConfigDiff => {
            crate::cli::config_cli::run_diff(json, &mut std::io::stdout().lock())
        }
        CliMode::Do { action } => {
            crate::cli::config_cli::run_do(&action, json, &mut std::io::stdout().lock())
        }
        CliMode::Profile(_) | CliMode::Session(_) | CliMode::Sync(_) => {
            Err(AppError::new(tessera_i18n::ids::ERROR_COMMAND_UNAVAILABLE))
        }
        headless @ (CliMode::DebugInfo { .. }
        | CliMode::DebugWindows { .. }
        | CliMode::DebugApps { .. }) => crate::cli::debug_cli::run(headless, json, platform),
    }
}

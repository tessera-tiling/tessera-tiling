// SPDX-License-Identifier: GPL-3.0-or-later
//! The command line: what the process was asked to do.
//!
//! The `clap` grammar lives in `args`, which `build.rs` also compiles to generate the completions
//! and the manual page; this module turns its result into a [`Cli`]. The other submodules are the
//! headless handlers of each verb.

mod args;
pub mod config_cli;
pub mod debug_cli;
#[cfg(target_os = "linux")]
pub mod gnome_extension;
#[cfg(target_os = "linux")]
pub mod kwin_script;
pub mod layout_cli;
#[cfg(target_os = "linux")]
pub mod service_cli;

pub use args::*;

use tessera_ui::preferences::navigation::SectionId;

use crate::{AppError, cli, message_ids, resolve_locale_from_env};

/// How the process was asked to start.
///
/// Both modes share one startup path and one `GApplication` id
/// ([`APPLICATION_ID`](crate::APPLICATION_ID)); the id registration is the lock that arbitrates which
/// process is the controller. The mode only decides whether the first
/// activation presents the preferences window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupMode {
    /// Present the preferences window: the application-menu entry, also what
    /// running `tessera` without arguments means.
    Preferences,
    /// Run the controller without showing a window: the autostart entry.
    Controller,
    /// Present only the preferences window, as a client of the running controller:
    /// the process spawned by a daemon whose UI cannot host the window itself. It
    /// never takes the single-instance claim, so a second launch never redirects it. It opens on
    /// the page named, or on the default one.
    PreferencesWindow(Option<SectionId>),
}

impl StartupMode {
    /// Whether the very first activation of the process shows a window.
    pub const fn presents_preferences_on_start(self) -> bool {
        matches!(self, Self::Preferences | Self::PreferencesWindow(_))
    }

    /// The mode the first activation follows. A launch whose backend lacks a permission it
    /// needs opens no window, so nothing asks for the permission before the user does: the
    /// tray's organize item leads to the Permissions page.
    pub const fn on_start(self, permission_missing: bool) -> Self {
        match self {
            Self::Preferences if permission_missing => Self::Controller,
            other => other,
        }
    }

    /// Whether the process is a controller candidate: only the daemon modes claim the
    /// single instance (the `GApplication` id, or the platform claim).
    pub const fn claims_single_instance(self) -> bool {
        !matches!(self, Self::PreferencesWindow(_))
    }
}

/// What the process was asked to do.
///
/// Everything except [`CliMode::Gui`] runs headlessly: it never initializes
/// GTK and returns once its output has been printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliMode {
    /// Start the GTK application (preferences window or controller).
    Gui(StartupMode),
    /// Print the localized command-line help without starting GTK.
    Help,
    /// Print the application version without starting GTK.
    Version,
    /// `tessera --debug-info [--include-apps]`: environment dump.
    DebugInfo { include_apps: bool },
    /// `tessera debug windows [--include-unmanaged] [--redact-window-titles]`.
    DebugWindows {
        include_unmanaged: bool,
        redact_titles: bool,
    },
    /// `tessera debug apps [--include-unmanaged]`.
    DebugApps { include_unmanaged: bool },
    /// `tessera service <command>`: explicit user-unit management.
    Service(ServiceCommand),
    /// `tessera gnome-extension install|remove [--yes]` and `status`: the opt-in GNOME Shell
    /// extension, changed only on the user's request.
    GnomeExtension(cli::GnomeExtensionAction),
    /// `tessera kwin-script install|remove [--yes]` and `status`: the opt-in KWin
    /// script, changed only on the user's request.
    KwinScript(cli::KwinScriptAction),
    /// `tessera layout new|check|watch|suggest`: scaffold, validate or watch a custom JavaScript
    /// layout, or show or apply each output's layout suggestion.
    Layout(cli::LayoutAction),
    /// `tessera sync status|set-folder|disable|now|resolve`: configuration sync through a folder.
    Sync(cli::SyncAction),
    /// `tessera config doctor`: inspect configuration file health and diagnostics.
    ConfigDoctor,
    /// `tessera config diff`: show configuration keys that differ from defaults.
    ConfigDiff,
    /// `tessera do <action>`: execute a canonical action on the running daemon.
    Do { action: String },
    /// `tessera profile list|status|use <name>|auto`: read or choose the daemon's context profile.
    Profile(cli::ProfileAction),
    /// `tessera session save|restore|list|show|delete|rename`: the daemon's saved window sessions.
    Session(cli::SessionAction),
}

/// A parsed command line: the [`CliMode`] plus the cross-cutting switches.
///
/// `Cli` compares equal to a bare [`CliMode`] when the modes match, so callers
/// that only care about the mode can `assert_eq!(parse_args(..)?, mode)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Cli {
    /// What to run.
    pub mode: CliMode,
    /// `--log`, `-v`, or `--verbose`: raise the default log level to `debug`.
    pub log: bool,
    /// `--json`: machine-readable output for debug and service commands.
    pub json: bool,
    /// Configuration overrides from command-line flags; the highest precedence
    /// layer, applied over the configuration file.
    pub overrides: tessera_config::ConfigOverrides,
}

impl Cli {
    /// Whether verbose logging was requested on the command line.
    pub const fn is_log_enabled(&self) -> bool {
        self.log
    }

    /// Whether JSON output was requested.
    pub const fn is_json(&self) -> bool {
        self.json
    }
}

impl PartialEq<CliMode> for Cli {
    fn eq(&self, other: &CliMode) -> bool {
        self.mode == *other
    }
}

/// Parses the arguments that follow the program name into a [`Cli`].
///
/// Unknown tokens, missing subcommands, and flags that do not apply to the chosen mode are rejected
/// with [`message_ids::USAGE`] naming the offender, so a typo never silently
/// starts the GUI.
pub fn parse_args<I, S>(args: I) -> Result<Cli, AppError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let values = args
        .into_iter()
        .map(|value| value.as_ref().to_owned())
        .collect::<Vec<_>>();
    let (parsed, override_flag) = parse_grammar(&values)?;
    Ok(Cli {
        mode: mode_of(&parsed, override_flag)?,
        log: parsed.log || parsed.verbose,
        json: json_of(&parsed),
        overrides: overrides_of(&parsed),
    })
}

/// Runs the `clap` grammar, converting help requests to the localized help
/// mode while preserving usage errors for invalid arguments. Alongside the
/// arguments it returns the first configuration override typed.
fn parse_grammar(values: &[String]) -> Result<(cli::CliArgs, Option<String>), AppError> {
    use clap::{CommandFactory, FromArgMatches, Parser};
    if values
        .iter()
        .any(|value| matches!(value.as_str(), "--help" | "-h" | "help"))
    {
        let mut parsed = cli::CliArgs::try_parse_from(["tessera"]).unwrap_or_else(|help| {
            assert_eq!(help.kind(), clap::error::ErrorKind::DisplayHelp);
            unreachable!()
        });
        parsed.help = true;
        return Ok((parsed, None));
    }
    let mut argv = vec!["tessera".to_owned()];
    argv.extend(values.iter().cloned());
    let mut command = cli::CliArgs::command();
    let parsed = command
        .try_get_matches_from_mut(argv)
        .and_then(|matches| Ok((cli::CliArgs::from_arg_matches(&matches)?, matches)));
    match parsed {
        Ok((parsed, matches)) => Ok((parsed, set_override(&matches))),
        Err(error) => Err(AppError::with_detail(
            message_ids::USAGE,
            usage_offender(&error.format(&mut command), values),
        )),
    }
}

/// The token a `clap` failure is about, for the usage error's detail.
fn usage_offender(error: &clap::Error, values: &[String]) -> String {
    let mut flags = values.iter().filter(|value| value.starts_with('-'));
    let message = error.to_string();
    let context = |kind| error.get(kind).map(ToString::to_string);
    let contextual = context(clap::error::ContextKind::InvalidArg)
        .or_else(|| context(clap::error::ContextKind::InvalidSubcommand));
    let invalid_value = context(clap::error::ContextKind::InvalidValue);
    if error.kind() == clap::error::ErrorKind::UnknownArgument {
        contextual
            .clone()
            .or_else(|| invalid_value.clone())
            .or_else(|| flags.next_back().cloned())
    } else if error.kind() == clap::error::ErrorKind::InvalidSubcommand {
        contextual
            .clone()
            .or_else(|| invalid_value.clone())
            .or_else(|| values.iter().find(|value| !value.starts_with('-')).cloned())
    } else if values.last().is_some_and(|value| {
        matches!(
            value.as_str(),
            "debug"
                | "service"
                | "gnome-extension"
                | "kwin-script"
                | "layout"
                | "sync"
                | "config"
                | "profile"
                | "session"
        )
    }) {
        values.last().cloned()
    } else if error.kind() == clap::error::ErrorKind::MissingSubcommand {
        values
            .iter()
            .rev()
            .find(|value| !value.starts_with('-'))
            .cloned()
    } else {
        contextual
            .clone()
            .or_else(|| invalid_value.clone())
            .or_else(|| flags.next().cloned())
    }
    .or(contextual)
    .or(invalid_value)
    .unwrap_or(message)
}

/// The configuration overrides the command line sets.
fn overrides_of(parsed: &cli::CliArgs) -> tessera_config::ConfigOverrides {
    let flags = &parsed.overrides;
    let mut overrides = tessera_config::ConfigOverrides::default();
    if flags.tiling_enabled {
        overrides.tiling_enabled = Some(true);
    }
    if flags.tiling_disabled {
        overrides.tiling_enabled = Some(false);
    }
    if flags.window_margins {
        overrides.window_margins = Some(true);
    }
    if flags.no_window_margins {
        overrides.window_margins = Some(false);
    }
    overrides.window_max_count = flags.window_max_count;
    overrides.window_margin_size = flags.window_margin_size;
    overrides
}

/// The first configuration override given on the command line, as `--flag`.
/// It walks the arguments `OverrideFlags` declares, so a new flag is covered
/// without a second list.
fn set_override(matches: &clap::ArgMatches) -> Option<String> {
    use clap::{Args, parser::ValueSource};
    cli::OverrideFlags::augment_args(clap::Command::new("overrides"))
        .get_arguments()
        .find(|arg| matches.value_source(arg.get_id().as_str()) == Some(ValueSource::CommandLine))
        .and_then(|arg| arg.get_long().map(|long| format!("--{long}")))
}

/// Rejects a flag that does not apply to the chosen mode: the first set flag
/// of `named` is the detail, and when only an `unnamed` one is set the detail
/// is `fallback`.
fn reject(
    named: &[(bool, &'static str)],
    unnamed: bool,
    fallback: &'static str,
) -> Result<(), AppError> {
    match named.iter().find(|(set, _)| *set) {
        Some((_, flag)) => Err(AppError::with_detail(message_ids::USAGE, *flag)),
        None if unnamed => Err(AppError::with_detail(message_ids::USAGE, fallback)),
        None => Ok(()),
    }
}

/// The GUI-mode flags, as one usage-error detail.
const GUI_FLAGS: &str = "--preferences/--autostart/--preferences-window";

/// What the parsed command line asks for. `override_flag` is the first
/// configuration override typed (see [`set_override`]). The root flags are
/// declared at the root only, so after a subcommand `clap` rejects them; this
/// only refuses the ones typed before it.
fn mode_of(parsed: &cli::CliArgs, override_flag: Option<String>) -> Result<CliMode, AppError> {
    if parsed.help {
        return Ok(CliMode::Help);
    }
    if parsed.version {
        return Ok(CliMode::Version);
    }
    if let Some(flag) = override_flag
        && (parsed.command.is_some() || parsed.debug_info)
    {
        return Err(AppError::with_detail(message_ids::USAGE, flag));
    }
    if parsed.command.is_some() {
        reject(
            &[
                (
                    parsed.preferences || parsed.autostart || parsed.preferences_window,
                    GUI_FLAGS,
                ),
                (parsed.debug_info, "--debug-info"),
                (parsed.include_apps, "--include-apps"),
                (parsed.json, "--json"),
            ],
            false,
            "",
        )?;
    }
    match &parsed.command {
        Some(cli::CliCommand::Service { action, .. }) => Ok(CliMode::Service(*action)),
        Some(cli::CliCommand::GnomeExtension { action }) => Ok(CliMode::GnomeExtension(*action)),
        Some(cli::CliCommand::KwinScript { action }) => Ok(CliMode::KwinScript(*action)),
        Some(cli::CliCommand::Layout { action, .. }) => Ok(CliMode::Layout(action.clone())),
        Some(cli::CliCommand::Sync { action }) => Ok(CliMode::Sync(action.clone())),
        Some(cli::CliCommand::Config { action, .. }) => match action {
            cli::ConfigAction::Doctor => Ok(CliMode::ConfigDoctor),
            cli::ConfigAction::Diff => Ok(CliMode::ConfigDiff),
        },
        Some(cli::CliCommand::Do { action, .. }) => Ok(CliMode::Do {
            action: action.clone(),
        }),
        Some(cli::CliCommand::Profile { action, .. }) => Ok(CliMode::Profile(action.clone())),
        Some(cli::CliCommand::Session { action, .. }) => Ok(CliMode::Session(action.clone())),
        Some(cli::CliCommand::Debug { action, flags, .. }) => debug_mode(action, *flags),
        None if parsed.debug_info => debug_info_mode(parsed),
        None => gui_mode(parsed),
    }
}

/// `tessera debug windows|apps`; the debug flags may sit before or after the
/// action.
fn debug_mode(action: &cli::DebugAction, flags: cli::DebugFlags) -> Result<CliMode, AppError> {
    match *action {
        cli::DebugAction::Windows { flags: after } => Ok(CliMode::DebugWindows {
            include_unmanaged: flags.include_unmanaged || after.include_unmanaged,
            redact_titles: flags.redact_window_titles || after.redact_window_titles,
        }),
        cli::DebugAction::Apps { include_unmanaged } => {
            reject(
                &[(flags.redact_window_titles, "--redact-window-titles")],
                false,
                "debug",
            )?;
            Ok(CliMode::DebugApps {
                include_unmanaged: flags.include_unmanaged || include_unmanaged,
            })
        }
    }
}

/// `tessera --debug-info [--include-apps]`.
fn debug_info_mode(parsed: &cli::CliArgs) -> Result<CliMode, AppError> {
    reject(
        &[(
            parsed.preferences || parsed.autostart || parsed.preferences_window,
            GUI_FLAGS,
        )],
        false,
        "--debug-info",
    )?;
    Ok(CliMode::DebugInfo {
        include_apps: parsed.include_apps,
    })
}

/// `tessera [--preferences | --autostart]`: no arguments means preferences.
fn gui_mode(parsed: &cli::CliArgs) -> Result<CliMode, AppError> {
    reject(
        &[
            (parsed.include_apps, "--include-apps"),
            (parsed.json, "--json"),
        ],
        false,
        "",
    )?;
    Ok(CliMode::Gui(if parsed.autostart {
        StartupMode::Controller
    } else if parsed.preferences_window {
        StartupMode::PreferencesWindow(match &parsed.page {
            Some(slug) => Some(
                SectionId::from_id(slug)
                    .ok_or_else(|| AppError::with_detail(message_ids::USAGE, "--page"))?,
            ),
            None => None,
        })
    } else {
        StartupMode::Preferences
    }))
}

/// Whether `--json` was typed: at the root for `--debug-info`, or on the
/// subcommand that prints JSON.
fn json_of(parsed: &cli::CliArgs) -> bool {
    parsed.json
        || match &parsed.command {
            Some(
                cli::CliCommand::Service { output, .. }
                | cli::CliCommand::Debug { output, .. }
                | cli::CliCommand::Layout { output, .. }
                | cli::CliCommand::Config { output, .. }
                | cli::CliCommand::Do { output, .. }
                | cli::CliCommand::Profile { output, .. }
                | cli::CliCommand::Session { output, .. },
            ) => output.json,
            _ => false,
        }
}

/// Renders localized command-line help: the core commands, then the usage lines of the
/// subcommands `extensions` add.
pub fn help_message(extensions: &crate::Extensions) -> String {
    let localizer = resolve_locale_from_env().localizer();
    let mut help = localizer.text("cli-help");
    for line in extensions.usage(&localizer) {
        help.push_str("\n  ");
        help.push_str(&line);
    }
    help
}

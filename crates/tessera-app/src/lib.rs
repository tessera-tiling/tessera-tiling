// SPDX-License-Identifier: GPL-3.0-or-later
//! Tessera composition root.
//!
//! The crate root is deliberately free of GTK, X11, YAML, and window-manager
//! access so that startup decisions are testable headlessly. `run_mode` is the
//! only entry point that touches those crates, and it lives in the `wiring`
//! adapter module: when a sibling crate changes an interface, the
//! reconciliation stays there.
//!
//! # Configuration path
//!
//! Tessera reads and writes `tessera.yml` in the per-user folder of the platform
//! (`platform::dirs()`):
//!
//! - Linux: `$XDG_CONFIG_HOME/tessera/tessera.yml`; when `XDG_CONFIG_HOME` is
//!   unset, empty, or not an absolute path (the XDG base directory
//!   specification requires an absolute path), `~/.config/tessera/tessera.yml`.
//! - macOS: `~/Library/Application Support/Tessera/tessera.yml`; the XDG
//!   variables are ignored. A folder a previous version kept at
//!   `$XDG_CONFIG_HOME/tessera` is moved there once at start. When that
//!   legacy folder is a link (a dotfiles setup), it stays in place and each of
//!   its entries is linked from the new folder.
//! - Windows: an absolute `XDG_CONFIG_HOME` wins: the file is
//!   `$XDG_CONFIG_HOME/tessera/tessera.yml`, with no existence check. Otherwise
//!   an existing `~/.config/tessera/tessera.yml` is read in place, else
//!   `Tessera\tessera.yml` under the roaming application data folder. If both
//!   of those two files exist, that is an error.
//!
//! A missing file is not an error: the application starts with built-in
//! defaults and reports one localized informational diagnostic.
//!
//! # Language
//!
//! `TESSERA_LANG` overrides `LC_ALL`, `LC_MESSAGES`, and `LANG`. An
//! unsupported override (a language no catalog ships) falls
//! back to English and yields a localized warning instead of a startup failure;
//! `TESSERA_LANG=auto` is the same as leaving it unset.
//! Once the controller has read its configuration, the `language` preference
//! ranks between `TESSERA_LANG` and the POSIX variables;
//! `--help`, `--version`, and any error before the configuration is read keep
//! the environment alone; a fatal error after it speaks the configured language.
//!
//! Every user-facing string is looked up in [`tessera_i18n`]; this crate never
//! embeds message prose.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
// `unsafe` lives only in `platform::ui_plugin` (the `dlopen` of UI plugins), which opts in itself.
#![deny(unsafe_code)]

/// The one literal of [`APPLICATION_ID`], as a macro so `concat!`/`include_str!`
/// can build the shipped data file names from it at compile time.
macro_rules! application_id {
    () => {
        "app.tesseratiling.Tessera"
    };
}
pub mod cli;
pub mod control;
pub mod platform;
pub mod runtime;
pub mod wiring;

mod entry;
mod error;
mod extensions;
mod locale;
mod paths;

pub use cli::{Cli, CliMode, StartupMode, help_message, parse_args};
pub use cli::{GnomeExtensionAction, KwinScriptAction, ServiceCommand};
pub use error::*;
pub use locale::*;
pub use paths::*;
pub use platform::apple_language;

pub use entry::{run, run_gui_exe};
pub use extensions::{
    ActiveCustomLayout, CliContribution, CommandHandler, ContextProfilePort,
    ContextProfilesFactory, CustomLayoutPort, DaemonService, Description, EvaluationOutcome,
    Extensions, Feature, FeatureGate, FinishedLayoutJob, LayoutResult, LayoutWaker, LicenseChange,
    LicenseHost, LicensePort, LicenseState, McpListenerFactory, McpListenerPort, NoContextProfiles,
    NoCustomLayouts, NoLicense, NoMcpListener, NoPages, ObservedContext, PageHost, PagePort,
    ProfileFacts, SessionLauncherFactory, SyncComputer, SyncConflict, SyncFacts, SyncFolderFactory,
    TrayContribution, WindowSessionFacts, source_hash, uniform_gate, uniform_state,
};
pub use wiring::{OperationTraceSpec, StartupEnv, run_mode};

/// Stable `GApplication` id of the controller.
///
/// The desktop entries in `crates/tessera-app/data/` and the running process must agree on this
/// value, otherwise a second launch would create a second controller instead of
/// activating the existing one.
pub const APPLICATION_ID: &str = application_id!();

/// Version embedded from this package's Cargo metadata.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Configuration directory name inside the XDG configuration base.
pub const CONFIG_DIRECTORY: &str = "tessera";

/// Configuration file name inside [`CONFIG_DIRECTORY`].
pub const CONFIG_FILE: &str = "tessera.yml";

/// The application-menu desktop entry shipped in `crates/tessera-app/data/`.
///
/// The name is the contract with the desktop environment: packaging installs
/// the file under this name in the XDG applications directory, and the XFCE
/// application menu shows it. `service_cli` uses the same name to
/// recognise an unmodified copy of this entry left in the autostart
/// directory, so the menu entry never starts Tessera at login.
pub const DESKTOP_ENTRY: &str = concat!(application_id!(), ".desktop");

/// The XDG autostart entry shipped in `crates/tessera-app/data/`.
///
/// The XDG autostart provider installs the file under this
/// name in the XDG autostart directory of the user, and the XFCE session runs
/// it when the session starts. The shipped file and the installed file carry
/// one name, so this constant is the single source of truth for both.
pub const AUTOSTART_ENTRY: &str = concat!(application_id!(), "-autostart.desktop");

/// Default `tracing` filter directive: `debug` with `--log`, otherwise `info`.
///
/// `RUST_LOG` always wins over this default.
pub const fn default_log_filter(verbose: bool) -> &'static str {
    if verbose { "debug" } else { "info" }
}

/// A log that leaves out of each line what is the person's own
/// ([`tessera_ui::redact::log_line`]). The subscriber writes one whole line at a time.
pub struct PrivateLog<W>(pub W);

impl<W: std::io::Write> std::io::Write for PrivateLog<W> {
    fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
        let text = String::from_utf8_lossy(line);
        self.0
            .write_all(tessera_ui::redact::log_line(&text).as_bytes())?;
        Ok(line.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

/// Installs the global `tracing` subscriber, writing to standard error so
/// that standard output stays clean for `--json`.
///
/// Honours `RUST_LOG`; without it the level is [`default_log_filter`], so the
/// localized `warn`/`error` diagnostics reach stderr with or without `--log`
/// (one subscriber, no duplicate lines). A second installation is reported
/// instead of panicking. Every line that is kept (a file, or the journal that reads
/// standard error) passes [`PrivateLog`]; a terminal shows the whole line to its reader.
pub fn init_logging(verbose: bool) -> Result<(), AppError> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_log_filter(verbose)));

    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    // The Finder, the login item and a Windows GUI-subsystem process give the app no readable
    // stderr: macOS keeps the lines in ~/Library/Logs/Tessera as well, Windows in
    // %LOCALAPPDATA%\Tessera\Logs. Linux also keeps a copy under XDG state.
    let installed = match tessera_logfile::LogTee::open(
        platform::dirs()
            .ok()
            .and_then(|dirs| dirs.log_file("tessera")),
    ) {
        Some(tee) => builder
            .with_ansi(false)
            .with_writer(move || PrivateLog(tee.clone()))
            .try_init(),
        None if std::io::IsTerminal::is_terminal(&std::io::stderr()) => {
            builder.with_writer(std::io::stderr).try_init()
        }
        None => builder
            .with_ansi(false)
            .with_writer(|| PrivateLog(std::io::stderr()))
            .try_init(),
    };
    installed
        // The tracing subscriber's error is foreign (no Tessera variant); its text is the technical detail.
        .map_err(|error| AppError::with_detail(message_ids::LOGGING_INIT, error.to_string()))
}

/// Starts the GUI: `migrate` first, then `launch`. A failure of either is handed to
/// `present` as the localized fatal text, in the language `language` holds, and then
/// returned, because a launch from Finder or at login has no readable standard error.
pub fn start_gui(
    migrate: impl FnOnce() -> Result<(), AppError>,
    launch: impl FnOnce() -> Result<(), AppError>,
    present: impl FnOnce(&str),
    language: &ProcessLanguage,
) -> Result<(), AppError> {
    migrate().and_then(|()| launch()).inspect_err(|error| {
        if error.message_id() != tessera_i18n::ids::ERROR_WINDOW_STOPPED {
            present(&fatal_message(error, language));
        }
    })
}

const CLI_PARSED: &str = "log-debug-cli-parsed";

/// Parses the command line and prepares the process for it: the log sink and the panic
/// hook. Both executables start here, so the same arguments mean the same thing in
/// `tessera` and `tessera-gui`. The panic hook speaks `language`, the value
/// the entry owns for the whole run.
pub fn start_process(
    arguments: impl IntoIterator<Item = String>,
    language: &ProcessLanguage,
) -> Result<Cli, AppError> {
    let cli = parse_args(platform::user_arguments(
        platform::host_platform(),
        arguments,
    ))?;
    start_logging(cli.is_log_enabled(), language);
    tracing::debug!(
        mode = ?cli.mode,
        json = cli.is_json(),
        "{}",
        resolve_locale_from_env().localizer().text(CLI_PARSED)
    );
    Ok(cli)
}

/// Starts the logging (verbose when `log`) and the panic hook of a command-line run.
pub(crate) fn start_logging(log: bool, language: &ProcessLanguage) {
    // A logging failure (a subscriber already installed) must not stop the
    // command the user actually asked for. `try_init` fails only after a
    // global subscriber exists (the earlier one, or ours when the `log`
    // bridge is already taken), so the warning still reaches stderr.
    if let Err(error) = init_logging(log) {
        tracing::warn!("{}", fatal_message(&error, language));
    }
    // After the logging: a panic is reported through the same sink.
    runtime::install_panic_hook(language.clone());
}

/// The startup mode `tessera-gui` runs. That executable has no console: any other mode
/// (`--help`, `--version`, `debug`, `service`, `mcp`, ...) would print where nobody reads,
/// so it is refused and belongs to `tessera`.
pub fn gui_exe_mode(mode: CliMode) -> Result<StartupMode, AppError> {
    match mode {
        CliMode::Gui(startup) => Ok(startup),
        _ => Err(AppError::new(message_ids::GUI_EXE_GUI_ONLY)),
    }
}

/// Starts the GUI of `mode` on the platform's UI: the one start both executables share. A
/// failure is presented where the platform shows one (a dialog when nobody reads standard
/// error) and returned. `language` follows the language the controller puts in force, so a
/// failure after the configuration speaks it.
pub fn run_gui(
    mode: StartupMode,
    overrides: &tessera_config::ConfigOverrides,
    language: &ProcessLanguage,
    extensions: Extensions,
) -> Result<(), AppError> {
    language.follow_switches();
    let ended = start_gui(
        platform::migrate_legacy_config,
        || {
            extensions.register_ui()?;
            let startup = wiring::StartupConfig::load(platform::dirs()?.config_file()?, overrides)?;
            platform::align_toolkit_language(startup.config());
            platform::notice_transient_location();
            platform::select_ui(startup.config(), mode).and_then(|selection| {
                wiring::run_mode_with_config(mode, selection, startup, extensions)
            })
        },
        |text| platform::present_fatal(text, language),
        language,
    );
    tessera_core::process_folders::remove_own();
    ended
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use crate::{AppError, ProcessLanguage, message_ids, start_gui};

    #[test]
    fn a_failed_migration_is_presented_and_stops_the_launch() {
        let presented = RefCell::new(Vec::new());
        let launched = RefCell::new(false);
        let result = start_gui(
            || Err(AppError::new(message_ids::CONFIG_MIGRATION)),
            || {
                *launched.borrow_mut() = true;
                Ok(())
            },
            |text| presented.borrow_mut().push(text.to_owned()),
            &ProcessLanguage::default(),
        );
        assert!(result.is_err());
        assert!(!*launched.borrow());
        assert_eq!(presented.borrow().len(), 1);
        assert!(!presented.borrow()[0].is_empty());
    }

    #[test]
    fn a_failed_launch_is_presented_and_a_clean_start_is_not() {
        let presented = RefCell::new(0);
        let failed = start_gui(
            || Ok(()),
            || Err(AppError::new(message_ids::CONFIG_PATH)),
            |_| *presented.borrow_mut() += 1,
            &ProcessLanguage::default(),
        );
        assert!(failed.is_err());
        assert_eq!(*presented.borrow(), 1);

        let started = start_gui(
            || Ok(()),
            || Ok(()),
            |_| *presented.borrow_mut() += 1,
            &ProcessLanguage::default(),
        );
        assert!(started.is_ok());
        assert_eq!(*presented.borrow(), 1);
    }

    /// The service manager starts the controller again: a dialog would wait for nobody.
    #[test]
    fn a_supervised_loss_fails_without_a_dialog() {
        let result = start_gui(
            || Ok(()),
            || Err(AppError::new(tessera_i18n::ids::ERROR_WINDOW_STOPPED)),
            |text| panic!("a dialog says {text}"),
            &ProcessLanguage::default(),
        );
        assert!(result.is_err(), "the process ends with a failure code");
    }

    #[test]
    fn default_rules_float_the_application_id() {
        assert!(
            tessera_core::rules::WindowRuleSet::default()
                .floating_rules
                .iter()
                .any(|rule| rule.id == crate::APPLICATION_ID)
        );
    }

    /// The path the app now takes from the platform directories is the one the
    /// library used to compute itself from `HOME`.
    #[test]
    fn the_macos_log_file_is_where_the_library_used_to_put_it() {
        let home = std::path::Path::new("/Users/ada");
        let dirs = crate::platform::PlatformDirs::from_base(
            Some(tessera_ui::Platform::MacOs),
            crate::platform::BaseDirs {
                home: home.to_path_buf(),
                config: home.join("Library/Preferences"),
                data: home.join("Library/Application Support"),
                state: None,
                runtime: None,
            },
            home.join(".config"),
            |_| None,
        );
        assert_eq!(
            dirs.log_file("tessera"),
            Some(home.join("Library/Logs/Tessera/tessera.log"))
        );
    }

    /// A GUI-subsystem process has no standard error, so its lines go to a file under the
    /// local application data folder (`%LOCALAPPDATA%`), not the roaming one the settings use.
    #[test]
    fn the_windows_log_file_is_under_the_local_application_data_folder() {
        let home = std::path::Path::new("/Users/ada");
        let local = home.join("AppData/Local");
        let dirs = crate::platform::PlatformDirs::from_base(
            Some(tessera_ui::Platform::Windows),
            crate::platform::BaseDirs {
                home: home.to_path_buf(),
                config: home.join("AppData/Roaming"),
                data: home.join("AppData/Roaming"),
                state: None,
                runtime: None,
            },
            home.join(".config"),
            |name| (name == "LOCALAPPDATA").then(|| local.clone().into_os_string()),
        );
        assert_eq!(
            dirs.log_file("tessera"),
            Some(local.join("Tessera/Logs/tessera.log"))
        );
    }
}

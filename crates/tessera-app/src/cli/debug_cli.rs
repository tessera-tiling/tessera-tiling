// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless diagnostics: `tessera debug windows`, `tessera debug apps`, and
//! `tessera --debug-info`.
//!
//! Nothing here initializes GTK. The window system is read through the
//! backend-neutral inspection facet, so any backend can supply the dump;
//! rendering is a set of pure functions over the collected data so the output
//! shapes are unit-tested without a display.
//!
//! Field labels and JSON keys are stable technical identifiers (like the
//! output of `lsusb` or `xrandr`), not prose, so they are deliberately not
//! localized: bug reports and scripts must see the same keys in every locale.
//! Failures are [`AppError`]s rendered through `tessera-i18n` by the caller.

use std::io::Write;
use std::path::PathBuf;

use tessera_backend::{
    AppDebugInfo, EnvironmentDebugInfo, InspectionRequest, InspectionScope, TitleVisibility,
    WindowDebugInfo,
};
use tessera_core::{ArrangementMode, TilingScope};
use tessera_ui::UiChoice;

use crate::platform::SessionEnvironment;
use crate::{AppError, CliMode, message_ids};

mod collect;
mod render;

pub use collect::{collect_debug_info, read_conciliator, render_ui_error, ui_status};

/// Why no UI provider can serve, already rendered in the report's language.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct UiRefusal(pub String);

impl UiRefusal {
    /// The rendered reason.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
use collect::{inspection_session, load_rules};
pub use render::{append_conciliator, render_apps, render_debug_info, render_windows};

/// State of the active configuration file at the time of the dump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigStatus {
    /// No file yet: built-in defaults are in effect.
    Missing,
    /// Loaded, with this many non-fatal diagnostics.
    Loaded { diagnostics: usize },
    /// Present but unusable; the text is the loader's error.
    Invalid(String),
}

impl ConfigStatus {
    fn key(&self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Loaded { .. } => "loaded",
            Self::Invalid(_) => "invalid",
        }
    }
}

/// Which inspection read the dump could not complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectionRead {
    /// The backend has no read-only inspection facet.
    Inspection,
    /// The session facts: window manager, desktops and outputs.
    Environment,
    /// The window inventory.
    Windows,
    /// The application inventory.
    Apps,
}

impl InspectionRead {
    /// The dump's stable spelling of this read.
    pub fn key(self) -> &'static str {
        match self {
            Self::Inspection => "inspection",
            Self::Environment => "environment",
            Self::Windows => "windows",
            Self::Apps => "apps",
        }
    }
}

/// One inspection read the dump could not complete.
///
/// The dump keeps the report whole and names the failure: an empty inventory
/// must never read like a healthy session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InspectionFailure {
    /// Which read failed.
    pub read: InspectionRead,
    /// The failure, in the report's language.
    pub error: String,
}

/// Everything `tessera --debug-info` prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugInfoReport {
    pub version: String,
    pub locale: String,
    /// `XDG_CURRENT_DESKTOP`.
    pub desktop: Option<String>,
    /// `XDG_SESSION_TYPE`.
    pub session_type: Option<String>,
    /// `DISPLAY`.
    pub display: Option<String>,
    /// What the host reports about itself (macOS: system, architecture, Accessibility grant,
    /// bundle, signature); empty where the session variables above say it all.
    pub host: Vec<crate::platform::HostFact>,
    pub config_path: Option<PathBuf>,
    pub config_status: ConfigStatus,
    /// Tiling scope of the reported session.
    pub scope: TilingScope,
    /// How layouts are shared between outputs in the reported session.
    pub arrangement: ArrangementMode,
    pub environment: EnvironmentDebugInfo,
    /// Operations available in the inspected backend session.
    pub capabilities: tessera_backend::CapabilityReport,
    /// Whether the adapter reports a mouse resize in a tiling session.
    pub reports_mouse_resize: bool,
    /// The inspected backend is wired but experimental (not a supported profile).
    pub backend_experimental: bool,
    /// Managed windows, titles always redacted: the dump is meant to be
    /// pasted into bug reports.
    pub windows: Vec<WindowDebugInfo>,
    /// Present only with `--include-apps`.
    pub apps: Option<Vec<AppDebugInfo>>,
    /// The inspection reads that failed, each named; empty when every read
    /// succeeded.
    pub inspection_failures: Vec<InspectionFailure>,
    /// The UI provider the controller would draw with, and why it is not the
    /// first choice; `Err` holds the rendered reason none can serve.
    pub ui: Result<UiChoice, UiRefusal>,
    /// The UI plugin libraries this process loaded (`TESSERA_UI_PLUGIN_DIR`), each with
    /// the providers it carries; empty when every provider is compiled in.
    pub ui_plugins: Vec<UiPluginDebugInfo>,
    /// Controls this system cannot back, by control id, each with its reason: they are left
    /// out of every preferences page and declared here.
    pub hidden_controls: std::collections::BTreeMap<String, String>,
}

/// One UI plugin library the process loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiPluginDebugInfo {
    pub path: PathBuf,
    /// The provider names it carries, in its own order.
    pub providers: Vec<String>,
}

/// Runs a headless mode, printing to standard output.
///
/// # Errors
///
/// Returns a usage error for modes that are not headless diagnostics, a
/// [`message_ids::BACKEND`] error when no inspection session can be opened, a
/// [`message_ids::BACKEND_RUNTIME`] error when the X server cannot be read, and a
/// [`message_ids::COMMAND`] error when standard output is unwritable.
pub fn run(
    mode: CliMode,
    json: bool,
    platform: Option<tessera_ui::Platform>,
) -> Result<(), AppError> {
    let stdout = std::io::stdout();
    run_to(mode, json, platform, &mut stdout.lock())
}

fn scope_of(include_unmanaged: bool) -> InspectionScope {
    if include_unmanaged {
        InspectionScope::All
    } else {
        InspectionScope::ManagedOnly
    }
}

/// [`run`] against an arbitrary writer.
pub fn run_to(
    mode: CliMode,
    json: bool,
    platform: Option<tessera_ui::Platform>,
    out: &mut impl Write,
) -> Result<(), AppError> {
    let text = match mode {
        CliMode::DebugWindows {
            include_unmanaged,
            redact_titles,
        } => {
            let rules = load_rules();
            let session = inspection_session(&SessionEnvironment::from_process())?;
            let inspection = session.inspection().map_err(AppError::backend_operation)?;
            let windows = inspection
                .windows(
                    InspectionRequest {
                        scope: scope_of(include_unmanaged),
                        titles: if redact_titles {
                            TitleVisibility::Redacted
                        } else {
                            TitleVisibility::Visible
                        },
                    },
                    &rules,
                )
                .map_err(AppError::backend_operation)?;
            render_windows(&windows, json)
        }
        CliMode::DebugApps { include_unmanaged } => {
            let rules = load_rules();
            let session = inspection_session(&SessionEnvironment::from_process())?;
            let inspection = session.inspection().map_err(AppError::backend_operation)?;
            let apps = inspection
                .apps(scope_of(include_unmanaged), &rules)
                .map_err(AppError::backend_operation)?;
            render_apps(&apps, json)
        }
        CliMode::DebugInfo { include_apps } => {
            let dump = render_debug_info(&collect_debug_info(include_apps, platform)?, json);
            let view = crate::platform::dirs()
                .ok()
                .and_then(|dirs| read_conciliator(dirs.runtime_dir().ok()?));
            append_conciliator(dump, view.as_ref(), json)
        }
        CliMode::Gui(_)
        | CliMode::Service(_)
        | CliMode::GnomeExtension(_)
        | CliMode::KwinScript(_)
        | CliMode::Layout(_)
        | CliMode::Sync(_)
        | CliMode::ConfigDoctor
        | CliMode::ConfigDiff
        | CliMode::Do { .. }
        | CliMode::Profile(_)
        | CliMode::Session(_)
        | CliMode::Help
        | CliMode::Version => {
            return Err(AppError::new(message_ids::NOT_DEBUG_MODE));
        }
    };
    writeln!(out, "{text}")
        // io::Error has no Tessera variant to map; its text is the technical detail.
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CONFIG_DIRECTORY, CONFIG_FILE};

    use super::collect::classify_config;

    fn env(variables: &[(&str, &str)]) -> tessera_i18n::LocaleEnv {
        tessera_i18n::LocaleEnv::from_vars(|name| {
            variables
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    fn config_file(text: &str) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        // The controller's layout: `<config home>/tessera/tessera.yml`.
        let path = dir.path().join(CONFIG_DIRECTORY).join(CONFIG_FILE);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        (dir, path)
    }

    /// The dump reports the language the controller speaks, which includes
    /// the `language` preference, not the environment alone.
    #[test]
    fn the_debug_info_locale_follows_the_language_preference() {
        let (_dir, path) = config_file("language: pt-BR\n");

        let (_, _, _, locale, _) = classify_config(&path, &env(&[("LANG", "en_US.UTF-8")]));
        assert_eq!(locale, "pt-BR");

        let (_, _, _, locale, _) = classify_config(
            &path,
            &env(&[("TESSERA_LANG", "en"), ("LANG", "pt_BR.UTF-8")]),
        );
        assert_eq!(locale, "en", "TESSERA_LANG outranks the preference");
    }

    /// The invalid-configuration text speaks the dump language: neither the English
    /// `Display` of the config error nor a raw message id.
    #[test]
    fn an_invalid_configuration_is_reported_in_the_dump_language() {
        let (_dir, path) = config_file("layouts: [unclosed\n");

        let (_, status, _, locale, _) = classify_config(&path, &env(&[("LANG", "pt_BR.UTF-8")]));

        assert_eq!(locale, "pt-BR");
        let ConfigStatus::Invalid(text) = status else {
            panic!("an unterminated sequence is invalid: {status:?}");
        };
        let sentence = tessera_i18n::Localizer::with_locale("pt-BR").text("error-config-parse");
        assert!(text.contains(&sentence), "{text}");
        assert!(!text.contains("error-config-parse"), "{text}");
    }

    /// `--debug-info` reports the file the controller reads: a copy in
    /// `XDG_CONFIG_DIRS` is never the controller's configuration.
    #[test]
    fn the_dump_reads_the_file_the_controller_reads() {
        use crate::platform::{BaseDirs, PlatformDirs};

        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let system = dir.path().join("system");
        std::fs::create_dir_all(system.join(CONFIG_DIRECTORY)).unwrap();
        std::fs::write(
            system.join(CONFIG_DIRECTORY).join(CONFIG_FILE),
            "language: pt-BR\n",
        )
        .unwrap();
        let base = BaseDirs {
            home: dir.path().to_path_buf(),
            config: home.clone(),
            data: dir.path().join("data"),
            state: None,
            runtime: None,
        };
        let dirs = PlatformDirs::from_base(Some(tessera_ui::Platform::Linux), base, home, |name| {
            (name == "XDG_CONFIG_DIRS").then(|| system.clone().into_os_string())
        });
        let native = dirs.config_file().unwrap();

        let (path, status, _, _, _) = classify_config(&native, &env(&[]));

        assert_eq!(path, Some(native));
        assert_eq!(status, ConfigStatus::Missing);
    }

    /// A mode that is not a diagnostic is its own message, with no
    /// English detail.
    #[test]
    fn a_mode_that_is_not_a_diagnostic_has_its_own_message() {
        let error = run_to(CliMode::Help, false, None, &mut Vec::new()).unwrap_err();
        assert_eq!(
            error.message_id(),
            tessera_i18n::ids::ERROR_APP_NOT_DEBUG_MODE
        );
        assert_eq!(error.detail(), None);
    }

    #[test]
    fn an_unusable_preference_leaves_the_environment_in_charge() {
        let (_dir, path) = config_file("language: xx\n");
        let (_, _, _, locale, _) = classify_config(&path, &env(&[("LC_ALL", "pt_BR.UTF-8")]));
        assert_eq!(locale, "pt-BR");

        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(path.parent().unwrap()).unwrap();
        let (_, status, _, locale, _) = classify_config(&path, &env(&[("LANG", "pt_BR.UTF-8")]));
        assert_eq!(status, ConfigStatus::Missing);
        assert_eq!(locale, "pt-BR");
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI provider seam: the session and `TESSERA_UI` environment values and the
//! selection of the provider this process opens.

use std::path::PathBuf;

use tessera_backend::SessionFacts;
use tessera_settings::UiStyle;
use tessera_ui::trust::ProcessTrust;
use tessera_ui::{
    Platform, UiChoice, UiError, UiFallback, UiForcedBy, UiRegistry, UiSelection, UiSessionFacts,
};

use super::NativePlatform;
use super::native::Native;
use crate::{AppError, StartupMode};
mod headless;
pub use headless::HeadlessRuntime;

/// The session variables the platform decisions read, owned so the facts can
/// borrow them; an empty value is unset. The one reader of these variables.
///
/// Pattern: none; a value read once and handed to every decision.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionEnvironment {
    /// `XDG_CURRENT_DESKTOP`.
    pub desktop: Option<String>,
    /// `XDG_SESSION_TYPE`.
    pub session_type: Option<String>,
    /// `DISPLAY`.
    pub display: Option<String>,
    /// `WAYLAND_DISPLAY`.
    pub wayland_display: Option<String>,
    /// `QT_QPA_PLATFORM`.
    pub qt_platform: Option<String>,
}

impl SessionEnvironment {
    /// Reads the values through `env`, which reads one variable.
    pub fn read(env: impl Fn(&str) -> Option<String>) -> Self {
        let set = |name: &str| env(name).filter(|value| !value.is_empty());
        Self {
            desktop: set("XDG_CURRENT_DESKTOP"),
            session_type: set("XDG_SESSION_TYPE"),
            display: set("DISPLAY"),
            wayland_display: set("WAYLAND_DISPLAY"),
            qt_platform: set("QT_QPA_PLATFORM"),
        }
    }

    /// The process session snapshot, owned by its caller.
    pub fn from_process() -> Self {
        static SESSION: std::sync::LazyLock<SessionEnvironment> =
            std::sync::LazyLock::new(|| SessionEnvironment::read(|name| std::env::var(name).ok()));
        SESSION.clone()
    }

    /// The facts the backend registry decides on.
    pub fn facts(&self) -> SessionFacts<'_> {
        SessionFacts::default()
            .with_desktop(self.desktop.as_deref())
            .with_session_type(self.session_type.as_deref())
            .with_display(self.display.as_deref())
    }

    /// The facts the backend registry decides on, accounting for Wayland
    /// session evidence when `XDG_SESSION_TYPE` is unset.
    pub fn backend_facts(&self) -> SessionFacts<'_> {
        let session_type = self
            .session_type
            .as_deref()
            .or_else(|| self.wayland_display.as_deref().map(|_| "wayland"));
        self.facts().with_session_type(session_type)
    }

    /// The platform's native session names when XDG values are absent.
    pub fn native_session() -> Option<(&'static str, &'static str)> {
        #[cfg(target_os = "macos")]
        {
            Some(("aqua", "macOS"))
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }
}

/// The UI providers of this process: AppKit on macOS, Win32 on Windows, and on Linux what the
/// plugin libraries bring (GTK and libadwaita from `libtessera_ui_plugin_gtk.so`). The registry
/// orders them by priority.
pub fn ui_registry() -> UiRegistry {
    Native::register_ui(UiRegistry::new())
}

/// The provider `TESSERA_UI` forces, if any; `env` reads one variable. A
/// blank value forces nothing.
pub fn ui_override_from(env: impl Fn(&str) -> Option<String>) -> Option<String> {
    env(tessera_ui::UI_OVERRIDE_VARIABLE)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// Maps a look name to the provider that serves it; the registry only knows
/// provider ids.
pub fn look_to_provider(look: &str) -> &str {
    let trimmed = look.trim();
    tessera_ui::UI_LOOKS
        .iter()
        .find(|look| look.name.eq_ignore_ascii_case(trimmed))
        .map_or(trimmed, |look| look.provider.as_str())
}

/// The environment values the UI probes read, owned so the facts can borrow
/// them; an empty value is unset.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UiEnvironment {
    session: SessionEnvironment,
    forced: Option<String>,
    /// Another libadwaita to load (`TESSERA_LIBADWAITA_PATH`), read once here.
    adwaita_library: Option<String>,
    configured: UiStyle,
    locale: Option<&'static str>,
    /// The user's colour-scheme choice, from the saved preferences.
    scheme: tessera_ui::color_scheme::SchemeChoice,
    /// Whether the process is elevated and its effective user, from the one privilege read
    /// of the root; `None` leaves the facts fail-closed.
    privilege: Option<(bool, u32)>,
    /// The home directory a refusal collapses to `~`.
    home: Option<PathBuf>,
    picture_directory: Option<PathBuf>,
}

impl UiEnvironment {
    /// Reads the values through `env`, which reads one variable.
    pub fn read(env: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            session: SessionEnvironment::read(&env),
            forced: ui_override_from(&env),
            configured: UiStyle::default(),
            locale: None,
            scheme: tessera_ui::color_scheme::SchemeChoice::default(),
            // Another libadwaita to load; `tessera-ui-adwaita::LIBRARY_PATH_VARIABLE`
            // names the same variable (that crate is a plugin dependency, not this one's).
            adwaita_library: env("TESSERA_LIBADWAITA_PATH"),
            privilege: None,
            home: None,
            picture_directory: None,
        }
    }

    /// The UI inputs captured once from the process.
    pub fn from_process() -> &'static Self {
        static ENVIRONMENT: std::sync::LazyLock<UiEnvironment> = std::sync::LazyLock::new(|| {
            let environment = UiEnvironment {
                session: SessionEnvironment::from_process(),
                forced: ui_override_from(|name| std::env::var(name).ok()),
                adwaita_library: std::env::var("TESSERA_LIBADWAITA_PATH").ok(),
                picture_directory: super::dirs()
                    .ok()
                    .and_then(|dirs| dirs.runtime_dir().ok())
                    .map(|path| path.join("notice-pictures")),
                ..UiEnvironment::default()
            };
            #[cfg(unix)]
            let environment =
                environment.with_privilege(&super::privilege(), super::home_for_reports());
            environment
        });
        &ENVIRONMENT
    }

    /// Adds the privilege of the process and its home directory, which a provider that loads
    /// native code judges it with.
    #[cfg(unix)]
    pub fn with_privilege(
        mut self,
        privilege: &super::trust::Privilege,
        home: Option<PathBuf>,
    ) -> Self {
        self.privilege = Some((privilege.is_elevated(), privilege.euid));
        self.home = home;
        self
    }

    /// The facts the probes of `os` see.
    pub fn facts(&self, os: Platform) -> UiSessionFacts<'_> {
        let session = &self.session;
        // GTK draws on X11 or Wayland; the window-manager backend decides
        // separately whether it can serve the session.
        let facts = UiSessionFacts::new(os)
            .with_desktop(session.desktop.as_deref())
            .with_session_type(session.session_type.as_deref())
            .with_display(
                session
                    .display
                    .as_deref()
                    .or(session.wayland_display.as_deref()),
            )
            .with_forced(self.request().0.map(look_to_provider))
            .with_qt_platform(session.qt_platform.as_deref())
            .with_locale(self.locale.unwrap_or(tessera_i18n::FALLBACK_LOCALE))
            .with_scheme(self.scheme)
            .with_adwaita_library(self.adwaita_library.as_deref())
            .with_picture_directory(self.picture_directory.as_deref());
        match self.privilege {
            Some((elevated, user)) => facts.with_trust(ProcessTrust {
                elevated,
                user,
                home: self.home.as_deref(),
            }),
            None => facts,
        }
    }

    /// The `TESSERA_UI` value, trimmed.
    pub fn forced(&self) -> Option<&str> {
        self.forced.as_deref()
    }

    /// Adds the language in force, which the providers open with.
    pub fn with_locale(mut self, locale: &'static str) -> Self {
        self.locale = Some(locale);
        self
    }

    /// Adds the colour-scheme choice in force, which the providers open with.
    pub fn with_scheme(mut self, scheme: tessera_ui::color_scheme::SchemeChoice) -> Self {
        self.scheme = scheme;
        self
    }

    /// Adds the `ui-style` the configuration asks for.
    pub fn with_configured(mut self, style: UiStyle) -> Self {
        self.configured = style;
        self
    }

    /// What asks for a provider and who asked: `TESSERA_UI` outranks `ui-style`;
    /// `auto` asks for nothing.
    pub fn request(&self) -> (Option<&str>, UiForcedBy) {
        match self.forced() {
            Some(forced) => (Some(forced), UiForcedBy::Environment),
            None => (self.configured.provider(), UiForcedBy::Configuration),
        }
    }
}

/// Maps a failed selection to the error `main` reports.
fn ui_error(error: UiError) -> AppError {
    AppError::ui(&error)
}

/// The running platform, as the UI providers name it.
fn ui_platform() -> Result<Platform, AppError> {
    super::running_platform().ok_or_else(|| ui_error(UiError::NoProviderCompiled))
}

/// The `ui-style` the configuration file asks for. A file that is missing or
/// does not load reads as `auto` here: the configuration's own load reports
/// its errors and unknown values once the application starts.
pub fn configured_ui_style(config: &tessera_config::AppConfig) -> UiStyle {
    config
        .preferences()
        .map(|preferences| preferences.ui_style)
        .unwrap_or_default()
}

/// The colour-scheme choice the saved preferences make; `System` when none is saved.
pub fn configured_scheme(
    config: &tessera_config::AppConfig,
) -> tessera_ui::color_scheme::SchemeChoice {
    config
        .preferences()
        .map(|preferences| tessera_ui::color_scheme::SchemeChoice::from(preferences.theme))
        .unwrap_or_default()
}

/// The user accent the saved preferences put in force; `None` is the system accent.
pub fn configured_accent(config: &tessera_config::AppConfig) -> Option<[u8; 3]> {
    config
        .preferences()
        .ok()
        .and_then(|preferences| preferences.accent_override())
}

/// Puts `accent` in force in this binary's listeners and in every UI plugin it loaded.
pub fn publish_accent(accent: Option<[u8; 3]>) {
    tessera_ui::plugin::notify_accent(accent);
    #[cfg(all(target_os = "linux", feature = "ui-plugins"))]
    super::ui_plugin::broadcast_accent(accent);
}

/// `environment` with what the configuration decides: the `ui-style`, and the language
/// the providers open with. That language is the one the controller puts in force once it
/// runs ([`crate::configured_locale`]), resolved here because no switch has happened yet.
pub fn with_configuration(
    environment: UiEnvironment,
    config: &tessera_config::AppConfig,
    links: &tessera_i18n::LocaleEnv,
) -> UiEnvironment {
    environment
        .with_configured(configured_ui_style(config))
        .with_locale(crate::configured_locale(config, links))
        .with_scheme(configured_scheme(config))
}

/// Selects and opens the UI provider of this process: `TESSERA_UI` first, then the
/// `ui-style` preference, then the best provider the session can serve. A controller
/// (`--autostart`) with no provider installed runs headless.
pub fn select_ui(
    config: &tessera_config::AppConfig,
    mode: StartupMode,
) -> Result<UiSelection, AppError> {
    // Before any provider opens, so its first paint already uses the user accent.
    publish_accent(configured_accent(config));
    let environment = with_configuration(
        UiEnvironment::from_process().clone(),
        config,
        &super::locale_env(),
    );
    let (requested, by) = environment.request();
    let selected = ui_registry().select(&environment.facts(ui_platform()?));
    let mut selection = or_headless(mode, selected).map_err(ui_error)?;
    selection.fallback = marked(selection.fallback, by, requested);
    Ok(selection)
}

/// The provider [`select_ui`] would open, found without opening anything,
/// for `tessera --debug-info`. Nothing opens, so the language the providers would
/// open with plays no part.
pub fn preview_ui(configured: UiStyle) -> Result<UiChoice, AppError> {
    let environment = UiEnvironment::from_process()
        .clone()
        .with_configured(configured);
    let (requested, by) = environment.request();
    let mut choice = ui_registry()
        .preview(&environment.facts(ui_platform()?))
        .map_err(ui_error)?;
    choice.fallback = marked(choice.fallback, by, requested);
    Ok(choice)
}

/// Records what asked for the provider a fallback could not honor. `look` is
/// the name the user asked for (`winui`), which the resolution maps to a
/// provider id (`winui`) for the registry lookup.
pub fn marked(
    fallback: Option<UiFallback>,
    by: UiForcedBy,
    look: Option<&str>,
) -> Option<UiFallback> {
    fallback.map(|mut fallback| {
        fallback.forced_by = by;
        if let Some(look) = look
            && fallback.forced.is_some()
        {
            fallback.forced = Some(look.to_owned());
        }
        fallback
    })
}

/// The provider id of a controller that runs without a UI provider.
pub const HEADLESS_UI: tessera_ui::UiProviderId = tessera_ui::UiProviderId::new("headless");

/// The controller tiles without a window when no provider is installed: only the
/// preferences need one. A provider counts as not installed when its plugin is missing,
/// or when it is the absent Qt plugin and not the session desktop's toolkit. An installed
/// provider that cannot open reports another reason and still fails, so a missing display
/// is reported and not hidden. The passed-over providers stay as the fallback reasons the
/// startup logs.
pub fn or_headless(
    mode: StartupMode,
    selected: Result<UiSelection, UiError>,
) -> Result<UiSelection, UiError> {
    let reasons = match selected {
        Err(UiError::NoProviderCompiled) => Vec::new(),
        Err(UiError::NoAvailableProvider { reasons })
            if reasons.iter().all(|(_, reason)| {
                matches!(
                    reason,
                    tessera_ui::UiUnavailableReason::PluginMissing { .. }
                        | tessera_ui::UiUnavailableReason::NotTheDesktopToolkit { .. }
                )
            }) =>
        {
            reasons
        }
        other => return other,
    };
    if mode != StartupMode::Controller {
        return Err(if reasons.is_empty() {
            UiError::NoProviderCompiled
        } else {
            UiError::NoAvailableProvider { reasons }
        });
    }
    Ok(UiSelection {
        id: HEADLESS_UI,
        application: tessera_ui::ApplicationHandle::from_runtime(HeadlessRuntime::new()),
        fallback: (!reasons.is_empty()).then(|| UiFallback {
            reasons,
            ..UiFallback::default()
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A build without a UI provider names its own failure: no English
    /// detail rides along.
    #[test]
    fn a_build_without_a_ui_provider_has_its_own_message() {
        let error = ui_error(UiError::NoProviderCompiled);
        assert_eq!(
            error.message_id(),
            crate::message_ids::PLATFORM_UNSUPPORTED_UI
        );
        assert_eq!(error.detail(), None);
    }
}

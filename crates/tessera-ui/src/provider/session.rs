// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session environment says, as a provider's probe reads it.

use super::Platform;
use crate::color_scheme::SchemeChoice;
use crate::trust::ProcessTrust;

/// What the session environment says, as a provider's probe reads it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UiSessionFacts<'a> {
    pub os: Platform,
    /// `XDG_CURRENT_DESKTOP`: a colon-separated list of desktop names.
    pub desktop: Option<&'a str>,
    /// `XDG_SESSION_TYPE`: `x11`, `wayland`, `tty`, ...
    pub session_type: Option<&'a str>,
    /// The display to draw on: `DISPLAY`, else `WAYLAND_DISPLAY`.
    pub display: Option<&'a str>,
    /// The provider requested by the composition root, normalized by the registry for probes.
    pub forced: Option<&'a str>,
    /// `QT_QPA_PLATFORM`: the Qt platform plugin the session asks for (`name:option`, fallbacks
    /// split by `;`), read once by the composition root.
    pub qt_platform: Option<&'a str>,
    /// Another libadwaita to load (`TESSERA_LIBADWAITA_PATH`), read once by the composition
    /// root; the provider judges it with [`trust`](Self::trust).
    pub adwaita_library: Option<&'a str>,
    /// The language in force when the provider opens, a shipped locale tag; the composition
    /// root fills it, so a provider words its own text without reading a process global.
    pub locale: &'a str,
    /// The privilege of the process, which the composition root reads once; a provider that
    /// loads native code judges it with this value. [`ProcessTrust::FAIL_CLOSED`] when unset.
    pub trust: ProcessTrust<'a>,
    /// The user's colour-scheme choice, filled by the composition root from the saved preferences.
    pub scheme: SchemeChoice,
    /// Private notification picture directory supplied by the composition root.
    pub picture_directory: Option<&'a std::path::Path>,
}

impl<'a> UiSessionFacts<'a> {
    /// Facts for `os` with no desktop, session type or display, and a fail-closed trust.
    pub const fn new(os: Platform) -> Self {
        Self {
            os,
            desktop: None,
            session_type: None,
            display: None,
            forced: None,
            qt_platform: None,
            adwaita_library: None,
            locale: tessera_i18n::FALLBACK_LOCALE,
            trust: ProcessTrust::FAIL_CLOSED,
            scheme: SchemeChoice::System,
            picture_directory: None,
        }
    }

    /// The language the provider words its text in.
    #[must_use]
    pub const fn with_locale(mut self, locale: &'a str) -> Self {
        self.locale = locale;
        self
    }

    /// `XDG_CURRENT_DESKTOP`.
    #[must_use]
    pub const fn with_desktop(mut self, desktop: Option<&'a str>) -> Self {
        self.desktop = desktop;
        self
    }

    /// `XDG_SESSION_TYPE`.
    #[must_use]
    pub const fn with_session_type(mut self, session_type: Option<&'a str>) -> Self {
        self.session_type = session_type;
        self
    }

    /// The display to draw on.
    #[must_use]
    pub const fn with_display(mut self, display: Option<&'a str>) -> Self {
        self.display = display;
        self
    }

    /// The provider asked for by name.
    #[must_use]
    pub const fn with_forced(mut self, forced: Option<&'a str>) -> Self {
        self.forced = forced;
        self
    }

    /// `QT_QPA_PLATFORM`.
    #[must_use]
    pub const fn with_qt_platform(mut self, qt_platform: Option<&'a str>) -> Self {
        self.qt_platform = qt_platform;
        self
    }

    /// Another libadwaita to load (`TESSERA_LIBADWAITA_PATH`).
    #[must_use]
    pub const fn with_adwaita_library(mut self, adwaita_library: Option<&'a str>) -> Self {
        self.adwaita_library = adwaita_library;
        self
    }

    /// The privilege of the process.
    #[must_use]
    pub const fn with_trust(mut self, trust: ProcessTrust<'a>) -> Self {
        self.trust = trust;
        self
    }

    /// The colour-scheme choice the user saved.
    #[must_use]
    pub const fn with_scheme(mut self, scheme: SchemeChoice) -> Self {
        self.scheme = scheme;
        self
    }
    /// The directory for private notification pictures.
    #[must_use]
    pub const fn with_picture_directory(mut self, path: Option<&'a std::path::Path>) -> Self {
        self.picture_directory = path;
        self
    }
}

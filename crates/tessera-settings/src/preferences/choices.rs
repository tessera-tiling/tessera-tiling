// SPDX-License-Identifier: GPL-3.0-or-later
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
pub use tessera_core::layout::SmartGapsMode;

/// The notification mechanism to use for application feedback.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationStyle {
    /// Native desktop notifications via FreeDesktop / D-Bus (default).
    #[default]
    System,
    /// Translucent, rounded HUD overlay window.
    Hud,
}

/// The look of the interface: `auto` lets the session pick, any other value
/// names the provider asked for (`TESSERA_UI` still wins over it).
///
/// An open value type, not an enum, so a provider is added
/// without touching the settings. The names a build offers come from its
/// registered providers; the file stores the name verbatim.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct UiStyle(Cow<'static, str>);

impl UiStyle {
    /// The session decides (default).
    pub const AUTO: Self = Self::new("auto");

    /// The look named `name`: lowercase, as the file and the provider spell it.
    pub const fn new(name: &'static str) -> Self {
        Self(Cow::Borrowed(name))
    }

    /// The stored spelling, which is also the provider name.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The provider name this value asks for; `None` for `auto`.
    pub fn provider(&self) -> Option<&str> {
        (*self != Self::AUTO).then(|| self.as_str())
    }
}

impl Default for UiStyle {
    fn default() -> Self {
        Self::AUTO
    }
}

/// What happens to the window-manager decorations (title bar and border) of
/// the windows Tessera tiles.
///
/// A closed choice the application matches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowDecorations {
    /// Every window keeps its decorations (default).
    #[default]
    Keep,
    /// Tiled windows lose their title bar and border; floating windows keep
    /// theirs.
    HideTiled,
}

/// The light or dark appearance of the interface: `auto` follows the system.
///
/// A closed choice the application matches. An unknown stored value is
/// reported by `tessera-config` and read as `auto`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreference {
    /// Follows the system appearance (default).
    #[default]
    Auto,
    /// Light appearance.
    Light,
    /// Dark appearance.
    Dark,
}

impl ThemePreference {
    /// Reads a stored `theme` value. An unknown name reads as `Auto`; the
    /// config layer reports it and keeps the file verbatim.
    pub fn from_value(value: &str) -> Self {
        match value {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::Auto,
        }
    }
}

/// What an MCP agent may do (the safe `read-only` is the default).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum McpMode {
    /// Inspect the desktop only.
    #[default]
    ReadOnly,
    /// Inspect and change windows.
    Control,
}

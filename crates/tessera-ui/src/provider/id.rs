// SPDX-License-Identifier: GPL-3.0-or-later
use std::fmt;

/// The name of one compiled-in UI provider: `gtk`, `adwaita`.
///
/// An open value type, not an enum, so a provider is added without touching the
/// neutral layer.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize)]
pub struct UiProviderId(&'static str);

impl<'de> serde::Deserialize<'de> for UiProviderId {
    fn deserialize<D: serde::Deserializer<'de>>(reader: D) -> Result<Self, D::Error> {
        crate::preferences::wire::interned::text(reader).map(Self)
    }
}

impl UiProviderId {
    /// Plain GTK 4, which follows the desktop's GTK theme.
    pub const GTK: Self = Self("gtk");
    /// libadwaita on top of GTK 4.
    pub const ADWAITA: Self = Self("adwaita");
    /// Qt 6 with Kirigami, from the run-time plugin `libtessera_ui_plugin_qt.so`.
    pub const QT: Self = Self("qt");
    /// iced, from the run-time plugin `libtessera_ui_plugin_iced.so`.
    pub const ICED: Self = Self("iced");

    /// The provider named `name`: lowercase, as the override spells it.
    pub const fn new(name: &'static str) -> Self {
        Self(name)
    }

    pub const fn as_str(self) -> &'static str {
        self.0
    }

    /// Whether `requested` (an override value) names this provider. The
    /// value is read like a name: surrounding blanks and case do not count.
    pub(super) fn is_named(self, requested: &str) -> bool {
        self.0.eq_ignore_ascii_case(requested.trim())
    }
}

impl fmt::Display for UiProviderId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.0)
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
/// Default for `language`: follow `TESSERA_LANG` and the POSIX locale
/// variables. The chain's own word, [`tessera_i18n::AUTO`].
pub const LANGUAGE_AUTO: &str = tessera_i18n::AUTO;

/// The interface language named by the `language` preference.
///
/// A closed value read with `match`. The resolution order
/// itself is [`tessera_i18n::requested_locale_from`], a Chain of
/// Responsibility kept as a list of data, where [`LanguagePreference::locale`]
/// is the second link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanguagePreference {
    /// `auto`, the default, or a blank value: `TESSERA_LANG` and the POSIX
    /// variables decide.
    Auto,
    /// A shipped locale, normalized (`pt` names `pt-BR`).
    Locale(&'static str),
    /// A value this build ships no catalog for. It is reported, stays in the
    /// file verbatim, and reads as [`LanguagePreference::Auto`].
    Unknown(String),
}

impl LanguagePreference {
    /// Reads a stored `language` value against the shipped locales. A blank
    /// value is `auto`, the way the chain skips a blank link, so it is not
    /// reported; the file keeps it as written.
    pub fn from_value(value: &str) -> Self {
        if value.trim().is_empty() || tessera_i18n::is_auto(value) {
            return Self::Auto;
        }
        tessera_i18n::shipped_locale_for(value)
            .map_or_else(|| Self::Unknown(value.to_owned()), Self::Locale)
    }

    /// The locale this preference adds to the resolution chain; `None`
    /// passes the request on to the environment.
    pub fn locale(&self) -> Option<&'static str> {
        match self {
            Self::Locale(locale) => Some(locale),
            Self::Auto | Self::Unknown(_) => None,
        }
    }
}

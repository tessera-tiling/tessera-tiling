// SPDX-License-Identifier: GPL-3.0-or-later
//! Failures of the libadwaita bridge that carry no library error text. `Display` is the
//! catalog id plus the argument with no translation; the words come from
//! [`NativeError::text`].

pub mod reason;

use tessera_i18n::Localizer;

/// A libadwaita call that cannot proceed.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum NativeError {
    /// GTK is not initialized on the calling thread.
    #[error("{}", self.message_id())]
    GtkNotInitialized,
    /// `adw_style_manager_get_default` returned null.
    #[error("{}", self.message_id())]
    StyleManagerNull,
    /// `AdwStyleManager` has no `color-scheme` property.
    #[error("{}", self.message_id())]
    NoColorScheme,
    /// `AdwColorScheme` has no value with this nick.
    #[error("{id}: {0}", id = self.message_id())]
    NoColorSchemeValue(&'static str),
    /// The library lacks an exported symbol.
    #[error("{id}: {0}", id = self.message_id())]
    MissingSymbol(&'static str),
}

impl NativeError {
    /// The catalog id of this failure.
    pub fn message_id(self) -> &'static str {
        match self {
            Self::GtkNotInitialized => "error-ui-adwaita-gtk-not-initialized",
            Self::StyleManagerNull => "error-ui-adwaita-style-manager-null",
            Self::NoColorScheme => "error-ui-adwaita-no-color-scheme",
            Self::NoColorSchemeValue(_) => "error-ui-adwaita-no-color-scheme-value",
            Self::MissingSymbol(_) => "error-ui-adwaita-missing-symbol",
        }
    }

    /// Renders the failure in the localizer's locale.
    pub fn text(self, localizer: &Localizer) -> String {
        match self {
            Self::NoColorSchemeValue(nick) => {
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("nick", nick);
                localizer.text_with(self.message_id(), &args)
            }
            Self::MissingSymbol(symbol) => {
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("symbol", symbol);
                localizer.text_with(self.message_id(), &args)
            }
            _ => localizer.text(self.message_id()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Locale parity lives in `tessera-i18n`; this checks the ids this enum names exist and
    /// render their argument.
    #[test]
    fn each_native_error_renders_from_the_english_catalog_with_its_argument() {
        let localizer = Localizer::with_locale("en");
        for (error, argument) in [
            (NativeError::GtkNotInitialized, None),
            (NativeError::StyleManagerNull, None),
            (NativeError::NoColorScheme, None),
            (
                NativeError::NoColorSchemeValue("force-dark"),
                Some("force-dark"),
            ),
            (NativeError::MissingSymbol("adw_init"), Some("adw_init")),
        ] {
            let text = error.text(&localizer);
            assert_ne!(text, error.message_id(), "{error:?}");
            if let Some(argument) = argument {
                assert!(text.contains(argument), "{text}");
            }
        }
    }

    /// `Display` is the id plus its argument with no translation; the words come from
    /// `text(&Localizer)`.
    #[test]
    fn display_is_the_untranslated_message_id_with_its_argument() {
        for (error, display) in [
            (
                NativeError::GtkNotInitialized,
                "error-ui-adwaita-gtk-not-initialized",
            ),
            (
                NativeError::StyleManagerNull,
                "error-ui-adwaita-style-manager-null",
            ),
            (
                NativeError::NoColorScheme,
                "error-ui-adwaita-no-color-scheme",
            ),
            (
                NativeError::NoColorSchemeValue("force-dark"),
                "error-ui-adwaita-no-color-scheme-value: force-dark",
            ),
            (
                NativeError::MissingSymbol("adw_init"),
                "error-ui-adwaita-missing-symbol: adw_init",
            ),
        ] {
            assert_eq!(error.to_string(), display);
        }
    }
}

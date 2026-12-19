// SPDX-License-Identifier: GPL-3.0-or-later
//! The Application page uses short helps with no command lines or environment
//! variables in a row, and the layouts-reset label ends with an ellipsis.

use tessera_i18n::{Localizer, shipped_locales};

#[test]
fn no_locale_puts_a_command_or_variable_in_the_language_or_tray_help() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let language = localizer.text("ui-tooltip-language");
        assert!(!language.contains("TESSERA_LANG"), "{locale}: {language}");
        let tray = localizer.text("ui-tooltip-show-tray-icon");
        assert!(!tray.contains("--preferences"), "{locale}: {tray}");
    }
}

/// Restoring the layouts asks for confirmation first, so the label ends with an ellipsis in every locale.
#[test]
fn restoring_layouts_asks_first_so_its_label_has_an_ellipsis() {
    for locale in shipped_locales() {
        let label = Localizer::with_locale(locale).text("ui-tray-reset-layouts");
        assert!(label.ends_with('…'), "{locale}: {label}");
    }
}
/// The Move menu of Layouts opens a list of places, so its label ends with an ellipsis in every
/// locale, as the prototype's "Move…".
#[test]
fn the_layouts_move_menu_label_has_an_ellipsis() {
    for locale in shipped_locales() {
        let label = Localizer::with_locale(locale).text("ui-layouts-move");
        assert!(label.ends_with('…'), "{locale}: {label}");
    }
}
#[test]
fn the_autostart_refusal_is_a_sentence_in_every_locale() {
    for locale in shipped_locales() {
        let refusal = Localizer::with_locale(locale).text("error-app-autostart-requires-approval");
        assert!(
            refusal.ends_with('.') || refusal.ends_with('。'),
            "{locale}: {refusal}"
        );
    }
}

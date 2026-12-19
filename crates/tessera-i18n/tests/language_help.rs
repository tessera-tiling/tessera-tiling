// SPDX-License-Identifier: GPL-3.0-or-later
//! Language field help is brief; no page carries the `TESSERA_LANG` precedence note.

use tessera_i18n::{Localizer, shipped_locales};

const FIELD_HELP: &str = "ui-tooltip-language";
const PRECEDENCE: &str = "ui-debug-language-precedence";

#[test]
fn no_locale_explains_the_language_override_in_the_field_help() {
    for locale in shipped_locales() {
        let help = Localizer::with_locale(locale).text(FIELD_HELP);
        assert_ne!(help, FIELD_HELP, "{locale}: the field help is missing");
        assert!(
            !help.contains("TESSERA_LANG"),
            "{locale}: the field help no longer explains the override: {help}"
        );
    }
}

#[test]
fn no_locale_keeps_the_language_precedence_note() {
    for locale in shipped_locales() {
        assert_eq!(
            Localizer::with_locale(locale).text(PRECEDENCE),
            PRECEDENCE,
            "{locale}: the About page no longer carries the language note"
        );
    }
}

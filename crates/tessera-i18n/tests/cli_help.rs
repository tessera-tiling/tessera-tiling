// SPDX-License-Identifier: GPL-3.0-or-later
//! The CLI help of every shipped locale fits an 80-column terminal.

use tessera_i18n::shipped_locales;

#[test]
fn the_cli_help_of_every_locale_fits_80_columns() {
    for locale in shipped_locales() {
        let help = tessera_i18n::Localizer::with_locale(locale).text("cli-help");
        assert!(!help.is_empty(), "{locale} has no cli-help");
        for (line, text) in help.lines().enumerate() {
            assert!(
                text.chars().count() <= 80,
                "{locale} line {}: {text}",
                line + 1
            );
        }
    }
}

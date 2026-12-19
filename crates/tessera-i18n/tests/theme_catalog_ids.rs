// SPDX-License-Identifier: GPL-3.0-or-later
//! Every shipped catalog defines the Application theme row's message ids.

use tessera_i18n::manifest::{catalog_source, message_ids};
use tessera_i18n::shipped_locales;

const THEME_IDS: &[&str] = &[
    "ui-label-theme",
    "ui-description-theme",
    "ui-choice-theme-auto",
    "ui-choice-theme-light",
    "ui-choice-theme-dark",
];

#[test]
fn every_shipped_locale_defines_the_theme_message_ids() {
    let locales = shipped_locales();
    assert_eq!(
        locales.len(),
        10,
        "expected ten shipped locales: {locales:?}"
    );
    for locale in locales {
        let source =
            catalog_source(locale).unwrap_or_else(|| panic!("catalog for {locale} is embedded"));
        let ids = message_ids(source);
        for id in THEME_IDS {
            assert!(ids.contains(*id), "{locale} is missing {id}");
        }
    }
}

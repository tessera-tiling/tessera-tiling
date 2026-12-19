// SPDX-License-Identifier: GPL-3.0-or-later
//! Every shipped catalog defines the Application accent rows' message ids.

use tessera_i18n::manifest::{catalog_source, message_ids};
use tessera_i18n::shipped_locales;

const ACCENT_IDS: &[&str] = &[
    "ui-label-accent-follow",
    "ui-description-accent-follow",
    "ui-label-accent-color",
    "ui-description-accent-color-locked",
    "ui-description-accent-color",
];

#[test]
fn every_shipped_locale_defines_the_accent_message_ids() {
    let locales = shipped_locales();
    assert_eq!(locales.len(), 10, "{locales:?}");
    for locale in locales {
        let source =
            catalog_source(locale).unwrap_or_else(|| panic!("catalog for {locale} is embedded"));
        let ids = message_ids(source);
        for id in ACCENT_IDS {
            assert!(ids.iter().any(|have| have == id), "{locale} lacks {id}");
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The messages the macOS shortcuts page reads to name a row's combination and a base-key
//! box keep their placeholders in every locale, so word order stays the catalog's.

use tessera_i18n::{manifest, shipped_locales};

fn line_of(locale: &str, id: &str) -> String {
    manifest::catalog_source(locale)
        .unwrap_or_else(|| panic!("{locale} has no embedded catalog"))
        .lines()
        .find(|line| line.starts_with(&format!("{id} =")))
        .unwrap_or_else(|| panic!("{locale}: no {id}"))
        .to_owned()
}

#[test]
fn every_locale_keeps_the_arguments_of_the_composed_labels() {
    for locale in shipped_locales() {
        let row = line_of(locale, "ui-shortcut-row-spoken");
        assert!(
            row.contains("{ $action }") && row.contains("{ $combination }"),
            "{locale}: {row}"
        );
        let base = line_of(locale, "ui-shortcuts-base-key-for");
        assert!(
            base.contains("{ $base }") && base.contains("{ $key }"),
            "{locale}: {base}"
        );
    }
}

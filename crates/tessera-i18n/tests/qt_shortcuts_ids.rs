// SPDX-License-Identifier: GPL-3.0-or-later
//! The messages the Qt shortcuts page reads keep their placeholders: the
//! name of the group choice and the name of the "More…" box of a row, which keeps its
//! `{ $action }` placeholder.

use tessera_i18n::{manifest, shipped_locales};

fn catalog_text(locale: &str) -> &'static str {
    manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} has no embedded catalog"))
}

#[test]
fn the_more_name_keeps_the_action_in_every_locale() {
    for locale in shipped_locales() {
        let line = catalog_text(locale)
            .lines()
            .find(|line| line.starts_with("ui-shortcut-more-for ="))
            .unwrap_or_else(|| panic!("{locale}: no ui-shortcut-more-for"));
        assert!(line.contains("{ $action }"), "{locale}: {line}");
    }
}

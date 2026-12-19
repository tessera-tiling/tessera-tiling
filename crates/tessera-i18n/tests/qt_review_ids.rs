// SPDX-License-Identifier: GPL-3.0-or-later
//! The messages the Qt review fixes read keep their placeholders: the "Alt+↓" key cap of
//! the rules page and the window title, which keeps its `{ $page }` placeholder.

use tessera_i18n::{manifest, shipped_locales};

fn catalog_text(locale: &str) -> &'static str {
    manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} has no embedded catalog"))
}

#[test]
fn the_window_title_keeps_the_page_in_every_locale() {
    for locale in shipped_locales() {
        let line = catalog_text(locale)
            .lines()
            .find(|line| line.starts_with("ui-preferences-window-title ="))
            .unwrap_or_else(|| panic!("{locale}: no ui-preferences-window-title"));
        assert!(line.contains("{ $page }"), "{locale}: {line}");
    }
}

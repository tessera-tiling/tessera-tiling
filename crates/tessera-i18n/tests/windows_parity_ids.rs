// SPDX-License-Identifier: GPL-3.0-or-later
//! The search result notice of the Windows preferences window keeps the placeholders of
//! `ui-nav-result-opened` in each locale.

use tessera_i18n::{Localizer, manifest, shipped_locales};

fn catalog_text(locale: &str) -> &'static str {
    manifest::catalog_source(locale).unwrap_or_else(|| panic!("{locale} has no embedded catalog"))
}

#[test]
fn the_result_notice_keeps_its_label_and_section_in_every_locale() {
    for locale in shipped_locales() {
        let line = catalog_text(locale)
            .lines()
            .find(|line| line.starts_with("ui-nav-result-opened ="))
            .unwrap_or_else(|| panic!("{locale}: no ui-nav-result-opened"));
        assert!(
            line.contains("{ $label }") && line.contains("{ $section }"),
            "{locale}: {line}"
        );
    }
}

/// The ids the Windows provider reads for the window, the tray, and the Layouts folds each
/// resolve to a text of their own in every shipped locale, not to the id itself.
#[test]
fn the_windows_provider_ids_resolve_in_every_locale() {
    let named = [
        "ui-nav-brand",
        "ui-nav-search-placeholder",
        "error-notification-delivery-unconfirmed",
        "ui-section-layouts-new-windows",
        "ui-section-layouts-capacity",
        "ui-section-layouts-custom",
        "ui-layouts-fold-new-windows",
        "ui-layouts-fold-capacity",
        "ui-layouts-fold-custom",
        "ui-layouts-folder-label",
        "ui-layouts-folder-hint",
        "ui-button-open-custom-layouts-folder",
        "ui-layouts-add-title",
    ];
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in named {
            let text = localizer.text(id);
            assert!(!text.is_empty() && text != id, "{locale}: {id}");
        }
    }
}

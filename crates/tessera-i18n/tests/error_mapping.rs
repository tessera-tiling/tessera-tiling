// SPDX-License-Identifier: GPL-3.0-or-later
//! `LayoutError` → catalog id mapping.
//!
//! The exhaustive `match` inside `layout_error_id` is the compile-time guard:
//! adding a variant without an id fails the build. `ALL` below keeps the runtime
//! checks total, so a new variant must be added here too.
//!
//! The application error categories are covered here as well: they are the ids
//! the app renders for a failed lifecycle or a rejected preference change, and
//! the catalog must keep every shipped locale in step with them.

use tessera_core::layout::LayoutError;
use tessera_i18n::{Localizer, layout_error_id, shipped_locales};

/// Every `LayoutError` variant with the id it must map to.
const ALL: [(LayoutError, &str); 5] = [
    (LayoutError::EmptyArea, "error-layout-empty-area"),
    (
        LayoutError::InvalidMainPaneCount,
        "error-layout-invalid-main-pane-count",
    ),
    (
        LayoutError::InvalidMainPaneRatio,
        "error-layout-invalid-main-pane-ratio",
    ),
    (
        LayoutError::DegenerateGeometry,
        "error-layout-degenerate-geometry",
    ),
    (
        LayoutError::FloorsExceedArea,
        "error-layout-floors-exceed-area",
    ),
];

#[test]
fn every_variant_maps_to_an_existing_id_in_every_locale() {
    for (error, expected) in ALL {
        assert_eq!(
            layout_error_id(&error),
            expected,
            "unexpected id for {error:?}"
        );

        for locale in shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let text = localizer.text(expected);

            assert_ne!(text, expected, "missing id {expected} in locale {locale}");
            assert!(
                !text.trim().is_empty(),
                "empty text for id {expected} in locale {locale}"
            );
        }
    }
}

#[test]
fn locales_differ_for_at_least_three_variants() {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");

    let differing = ALL
        .iter()
        .filter(|(error, _)| {
            let id = layout_error_id(error);
            english.text(id) != portuguese.text(id)
        })
        .count();

    assert!(
        differing >= 3,
        "only {differing} layout errors differ between en and pt-BR"
    );
}

/// The application error categories the catalog must carry.
///
/// The ids are spelled out here because `tessera-i18n` cannot depend on
/// `tessera-app` (the dependency runs the other way): this list is the
/// catalog-side contract, and `tessera-app` keeps the same ids in its own
/// `message_ids` module.
const APP_CATEGORIES: [(&str, &str); 7] = [
    ("backend-runtime", "error-app-backend-runtime"),
    ("backend-unsupported", "error-app-backend-unsupported"),
    ("lifecycle", "error-app-lifecycle"),
    ("decorations-restore", "error-app-decorations-restore"),
    ("preferences-config", "error-app-preferences-config"),
    ("preferences-change", "error-app-preferences-change"),
    ("preferences-partial", "error-app-preferences-partial"),
];

/// The generic categories the specialized ones must not collapse into.
const GENERIC_CATEGORIES: [(&str, &str); 2] = [
    ("backend", "error-app-backend"),
    ("config-load", "error-app-config-load"),
];

#[test]
fn app_error_categories_differ_between_english_and_portuguese() {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");

    for (category, id) in APP_CATEGORIES {
        assert_ne!(
            english.text(id),
            portuguese.text(id),
            "the {category} category is not translated: {id} reads the same in en and pt-BR"
        );
    }
}

#[test]
fn specialized_categories_do_not_collapse_into_the_generic_ones() {
    let english = Localizer::with_locale("en");

    for (category, id) in APP_CATEGORIES {
        for (generic, generic_id) in GENERIC_CATEGORIES {
            assert_ne!(
                id, generic_id,
                "the {category} category must not reuse the generic {generic} id"
            );
            assert_ne!(
                english.text(id),
                english.text(generic_id),
                "the {category} category must not read like the generic {generic} category"
            );
        }
    }
}

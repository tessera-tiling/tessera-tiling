// SPDX-License-Identifier: GPL-3.0-or-later
//! Validation of the message keys added by the preferences redesign.
//!
//! The navigation shell, the search, and the per-section states introduce new
//! catalog ids. Every id must resolve and follow the id naming rule.

mod common;

use tessera_i18n::Localizer;

/// Keys added for the lateral navigation, the search, and the section states.
const REDESIGN_KEYS: &[&str] = &[
    // Navigation shell
    "ui-nav-label-organization",
    "ui-nav-label-input",
    "ui-nav-search-placeholder",
    "ui-nav-search-label",
    "ui-nav-sections-label",
    "ui-nav-back",
    "ui-nav-search-no-results",
    "ui-nav-search-no-results-hint",
    "ui-nav-result-in-section",
    // Floating notice of the window ("toast")
    "ui-toast-undo",
    // Destinations of an adjustment
    "ui-destination-saved",
    "ui-destination-session",
    "ui-destination-unavailable",
    "ui-destination-saved-hint",
    "ui-destination-session-hint",
    "ui-destination-unavailable-hint",
    // Section states
    "ui-section-mouse-focus",
    "ui-section-mouse-movement",
    "ui-section-layouts-session-hint",
    "ui-section-general-monitors",
    "ui-section-debug-summary",
    "ui-section-debug-details",
    "ui-section-layouts-cycle",
    "ui-section-layouts-available",
    "ui-section-empty-shortcuts",
    // Debug
    "ui-debug-refresh",
    "ui-debug-refreshed",
    "ui-debug-copy-confirmed",
    "ui-debug-privacy-warning",
    "ui-debug-snapshot-missing",
    "ui-debug-snapshot-collected",
    "ui-debug-snapshot-failed",
    // Mouse
];

#[test]
fn search_synonyms_exist_for_every_section_in_both_locales() {
    // The search indexes localized labels plus localized synonyms. A section
    // without a synonym would be unreachable by the words people actually use.
    let en = Localizer::with_locale("en");
    let pt = Localizer::with_locale("pt-BR");

    for key in [
        "ui-search-synonym-spacing",
        "ui-search-synonym-margins",
        "ui-search-synonym-monitors",
        "ui-search-synonym-layouts",
        "ui-search-synonym-shortcuts",
        "ui-search-synonym-floating",
        "ui-search-synonym-mouse",
        "ui-search-synonym-debug",
        "ui-search-synonym-padding",
        "ui-search-synonym-cycle",
        "ui-search-synonym-tiling",
        "ui-search-synonym-main-area",
        "ui-search-synonym-workspaces",
    ] {
        assert_ne!(en.text(key), key, "en: {key}");
        assert_ne!(pt.text(key), key, "pt: {key}");
    }
}

#[test]
fn every_new_catalog_id_is_lowercase_and_hyphen_separated() {
    // Fluent identifiers cannot contain dots, so the new ids must stay
    // lowercase and hyphen-separated.
    for &key in REDESIGN_KEYS {
        common::assert_id_naming(key);
    }

    const SYNONYM_KEYS: &[&str] = &[
        "ui-search-synonym-spacing",
        "ui-search-synonym-margins",
        "ui-search-synonym-monitors",
        "ui-search-synonym-layouts",
        "ui-search-synonym-shortcuts",
        "ui-search-synonym-floating",
        "ui-search-synonym-mouse",
        "ui-search-synonym-debug",
        "ui-search-synonym-padding",
        "ui-search-synonym-cycle",
        "ui-search-synonym-tiling",
        "ui-search-synonym-main-area",
        "ui-search-synonym-workspaces",
    ];

    for &key in SYNONYM_KEYS {
        common::assert_id_naming(key);
    }
}

/// `ui-nav-search-result-count` resolves for every count without a missing-variant
/// error, carries the count, and picks the CLDR plural category of each shipped
/// locale: two counts read the same noun form exactly when their category is equal.
#[test]
fn search_result_count_picks_the_plural_category_in_every_locale() {
    use fluent::{FluentBundle, FluentError, FluentResource};
    use i18n_embed::unic_langid::LanguageIdentifier;

    // Category class of counts [0, 1, 2, 5, 21] per locale (equal number = same form).
    // pt-BR: CLDR puts 0 in `one`, but an exact [0] makes it read as plural.
    // fr: CLDR puts 0 and 1 in `one`. ru: 0 and 5 are `many`, 1 and 21 `one`, 2 `few`.
    let classes_by_locale: &[(&str, [u8; 5])] = &[
        ("de", [0, 1, 0, 0, 0]),
        ("en", [0, 1, 0, 0, 0]),
        ("es", [0, 1, 0, 0, 0]),
        ("fr", [1, 1, 0, 0, 0]),
        ("it", [0, 1, 0, 0, 0]),
        ("ja", [0, 0, 0, 0, 0]),
        ("ko", [0, 0, 0, 0, 0]),
        ("pt-BR", [0, 1, 0, 0, 0]),
        ("ru", [2, 1, 3, 2, 1]),
        ("zh-CN", [0, 0, 0, 0, 0]),
    ];

    let counts: [u128; 5] = [0, 1, 2, 5, 21];

    for &(locale, classes) in classes_by_locale {
        let ftl = tessera_i18n::manifest::catalog_source(locale).expect("catalog exists");
        let language: LanguageIdentifier = locale.parse().expect("valid language tag");
        let resource = FluentResource::try_new(ftl.to_owned()).expect("catalog parses");
        let mut bundle = FluentBundle::new(vec![language]);
        bundle.set_use_isolating(false);
        bundle.add_resource(resource).expect("no duplicate ids");

        let message = bundle
            .get_message("ui-nav-search-result-count")
            .unwrap_or_else(|| panic!("key missing in {locale}"));
        let pattern = message.value().expect("message has a value");

        let localizer = Localizer::with_locale(locale);

        // The text with the count removed is the noun form the category selected.
        let mut forms = Vec::new();
        for &count in &counts {
            let mut args = fluent::FluentArgs::new();
            args.set("count", count);

            let mut errors: Vec<FluentError> = Vec::new();
            let output = bundle.format_pattern(pattern, Some(&args), &mut errors);
            assert!(
                errors.is_empty(),
                "format errors for count {count} in {locale}: {errors:?}"
            );
            assert!(
                output.contains(&count.to_string()),
                "count {count} is lost in {locale}: {output}"
            );
            assert_eq!(
                localizer.text_with("ui-nav-search-result-count", &args),
                output,
                "localizer and bundle disagree for count {count} in {locale}"
            );
            forms.push(output.replace(&count.to_string(), ""));
        }

        for i in 0..counts.len() {
            for j in 0..counts.len() {
                assert_eq!(
                    forms[i] == forms[j],
                    classes[i] == classes[j],
                    "{locale}: counts {} and {} fall in the wrong plural category",
                    counts[i],
                    counts[j]
                );
            }
        }
    }
}

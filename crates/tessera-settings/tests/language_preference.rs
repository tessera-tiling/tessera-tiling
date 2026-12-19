// SPDX-License-Identifier: GPL-3.0-or-later
//! `LanguagePreference` reads a stored `language` value against shipped locales.

use tessera_settings::LanguagePreference;

#[test]
fn regional_variants_of_portuguese_collapse_onto_pt_br() {
    for variant in ["pt", "pt-PT", "pt-AO", "pt_MZ.UTF-8"] {
        let preference = LanguagePreference::from_value(variant);
        assert_eq!(preference, LanguagePreference::Locale("pt-BR"), "{variant}");
        assert_eq!(preference.locale(), Some("pt-BR"));
    }
}

#[test]
fn regional_variants_of_english_collapse_onto_en() {
    for variant in ["en", "en-US", "en-GB", "en_CA.UTF-8", "en-AU"] {
        let preference = LanguagePreference::from_value(variant);
        assert_eq!(preference, LanguagePreference::Locale("en"), "{variant}");
        assert_eq!(preference.locale(), Some("en"));
    }
}

#[test]
fn auto_and_blank_pass_the_request_on() {
    for value in ["auto", "AUTO", " auto ", "", "  "] {
        let preference = LanguagePreference::from_value(value);
        assert_eq!(preference, LanguagePreference::Auto, "{value:?}");
        assert_eq!(preference.locale(), None);
    }
}

#[test]
fn a_language_without_a_catalog_is_unknown_and_reads_as_auto() {
    let preference = LanguagePreference::from_value("klingon");
    assert_eq!(
        preference,
        LanguagePreference::Unknown("klingon".to_owned())
    );
    assert_eq!(preference.locale(), None);
}

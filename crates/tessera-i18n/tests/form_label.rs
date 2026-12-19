// SPDX-License-Identifier: GPL-3.0-or-later
//! `ui-form-label` closes the label of a flat form row with each language's colon.

use tessera_i18n::Localizer;

fn label(locale: &str) -> String {
    Localizer::with_locale(locale).text_with_pairs("ui-form-label", &[("label", "Margin".into())])
}

#[test]
fn the_colon_follows_the_punctuation_of_the_language() {
    assert_eq!(label("en"), "Margin:");
    assert_eq!(label("fr"), "Margin\u{a0}:");
    assert_eq!(label("ja"), "Margin：");
    assert_eq!(label("zh-CN"), "Margin：");
}

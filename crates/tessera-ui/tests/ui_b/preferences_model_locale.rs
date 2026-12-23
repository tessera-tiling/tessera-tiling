// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences snapshot carries the language in force, so a provider words
//! the window from the snapshot instead of a process-global localizer.

use tessera_i18n::{FALLBACK_LOCALE, Localizer, shipped_locales};
use tessera_settings::Settings;
use tessera_ui::preferences::PreferencesModel;

#[test]
fn from_config_carries_the_locale_of_the_localizer() {
    let model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("pt-BR"));

    assert_eq!(model.locale, "pt-BR");
}

#[test]
fn new_carries_the_locale_of_the_localizer() {
    let model = PreferencesModel::new(&Localizer::with_locale("pt-BR"));

    assert_eq!(model.locale, "pt-BR");
}

#[test]
fn every_shipped_locale_is_carried_unchanged() {
    for tag in shipped_locales() {
        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(tag));

        assert_eq!(model.locale, tag);
    }
}

#[test]
fn an_unshipped_tag_degrades_to_the_fallback_locale() {
    let model = PreferencesModel::new(&Localizer::with_locale("xx-ZZ"));

    assert_eq!(model.locale, FALLBACK_LOCALE);
}

#[test]
fn the_model_rebuilds_a_localizer_for_its_locale() {
    let model = PreferencesModel::new(&Localizer::with_locale("pt-BR"));
    let rebuilt = model.localizer();
    let original = Localizer::with_locale("pt-BR");

    assert_eq!(rebuilt.locale(), "pt-BR");
    assert_eq!(
        rebuilt.text("ui-preferences-title"),
        original.text("ui-preferences-title")
    );
}

#[test]
fn the_chosen_language_does_not_replace_the_language_in_force() {
    let mut settings = Settings::default();
    settings.preferences.language = "en".to_owned();
    let model = PreferencesModel::from_config(settings, &Localizer::with_locale("pt-BR"));

    assert_eq!(model.locale, "pt-BR");
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The interface-language selector as the model sees it: the ids it shows and
//! the stored language read from the configuration. Moved from the Linux-only
//! GTK binary.

use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::Settings;
use tessera_ui::preferences::preference_control_id;
use tessera_ui::{PreferencesChange, PreferencesModel};

/// Every id the selector adds to the catalog.
const LANGUAGE_IDS: &[&str] = &[
    "ui-label-language",
    "ui-tooltip-language",
    "ui-language-auto",
];

#[test]
fn the_language_ids_exist_in_every_locale() {
    let english = Localizer::with_locale("en");
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in LANGUAGE_IDS {
            let text = localizer.text(id);
            assert!(
                !text.trim().is_empty() && text != *id,
                "{locale}: {id} does not resolve"
            );
            if locale != "en" {
                assert_ne!(
                    text,
                    english.text(id),
                    "{locale}: {id} resolves to the English fallback"
                );
            }
        }
    }
}

#[test]
fn the_language_change_names_its_control() {
    assert_eq!(
        preference_control_id(
            &PreferencesChange::SetLanguage(Some("pt-BR")),
            Default::default()
        ),
        tessera_i18n::ids::UI_LABEL_LANGUAGE
    );
    assert_eq!(
        preference_control_id(&PreferencesChange::SetLanguage(None), Default::default()),
        tessera_i18n::ids::UI_LABEL_LANGUAGE
    );
}

/// The stored `language` reaches the model as a shipped locale, and `auto`
/// and a value this build does not ship both read as no choice.
#[test]
fn the_model_reads_the_stored_language() {
    let configured = |language: &str| {
        let mut config = Settings::default();
        config.preferences.language = language.to_owned();
        PreferencesModel::from_config(config, &Localizer::with_locale("en"))
            .general
            .language
    };

    assert_eq!(configured("pt-BR"), Some("pt-BR"));
    assert_eq!(configured("en"), Some("en"));
    assert_eq!(
        configured("pt-br"),
        Some("pt-BR"),
        "the case of a tag does not matter"
    );
    assert_eq!(
        configured("pt_BR"),
        Some("pt-BR"),
        "an underscore reads as a hyphen"
    );
    assert_eq!(configured("auto"), None);
    assert_eq!(configured("xx"), None, "an unknown value reads as auto");
}

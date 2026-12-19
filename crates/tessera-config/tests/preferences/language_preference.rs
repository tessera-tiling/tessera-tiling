// SPDX-License-Identifier: GPL-3.0-or-later
//! A `language` value this build ships no catalog for is reported once, kept
//! in the file verbatim across saves, and read as `auto`, so the environment
//! decides the language.

use std::fs;

use tessera_config::{AppConfig, RawValue, load_config, save_config};
use tessera_i18n::{LocaleSources, requested_locale_from};
use tessera_settings::LanguagePreference;

const UNKNOWN_LANGUAGE_ID: &str = "error-config-unknown-language";

fn reports_of(config_path: &std::path::Path, unknown: &str) -> AppConfig {
    let (config, diagnostics) = load_config(config_path).expect("load_config");
    let reported: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.field.as_deref() == Some("language"))
        .collect();
    assert_eq!(reported.len(), 1, "{diagnostics:?}");
    assert_eq!(reported[0].code, UNKNOWN_LANGUAGE_ID);
    assert_eq!(reported[0].detail, unknown);
    assert!(
        tessera_i18n::manifest::catalog_ids().contains(reported[0].code.as_str()),
        "the diagnostic id must exist in the catalogs"
    );
    assert_eq!(
        config.language(),
        LanguagePreference::Unknown(unknown.to_owned())
    );
    assert_eq!(
        config.extra.get("language"),
        Some(&RawValue::String(unknown.to_owned()))
    );
    config
}

#[test]
fn an_unknown_language_is_reported_kept_across_saves_and_treated_as_auto() {
    assert_eq!(AppConfig::default().language(), LanguagePreference::Auto);

    let unknown = "tlh-Klingon-Custom";
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("config.yml");
    fs::write(
        &path,
        format!("language: {unknown}\nmouse-follows-focus: true\n"),
    )
    .expect("write config");

    let mut config = reports_of(&path, unknown);

    // Treated as `auto`: no locale of its own, so the fallback or the system decides.
    assert_eq!(config.language().locale(), None);
    let resolve = |system: &[String]| {
        requested_locale_from(LocaleSources {
            tessera_lang: None,
            language: config.language().locale(),
            system,
        })
    };
    assert_eq!(resolve(&[]), "en");
    assert_eq!(resolve(&["pt_BR.UTF-8".into()]), "pt-BR");

    // An unrelated change saved: the value stays in the file and is still reported.
    let mut preferences = config.preferences().expect("preferences");
    preferences.mouse_follows_focus = false;
    config
        .set_preferences(&preferences)
        .expect("set_preferences");
    save_config(&path, &config).expect("save_config");

    let saved = fs::read_to_string(&path).expect("read saved config");
    assert!(saved.contains(&format!("language: {unknown}")), "{saved}");
    assert!(saved.contains("mouse-follows-focus: false"), "{saved}");
    reports_of(&path, unknown);
}

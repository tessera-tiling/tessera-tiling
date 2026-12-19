// SPDX-License-Identifier: GPL-3.0-or-later
//! Locale resolution order and language preference contract.
//!
//! Contract verified:
//! - "Locale resolution order: `TESSERA_LANG`, the `language` preference (unless
//!   `auto`, the default), `LC_ALL`, `LC_MESSAGES`, `LANG`, then `en`.
//!   A regional variant or script collapses onto the catalog of its language
//!   (`es_MX` -> `es`, `pt_PT` -> `pt-BR`, `zh_SG` -> `zh-CN`); a language
//!   without a catalog -> `en`. An unknown `language` value is reported, kept
//!   in the file, and read as `auto`."

use std::fs;

use tessera_config::{AppConfig, ConfigDiagnostic, load_config, save_config};
use tessera_i18n::{LocaleSources, requested_locale_from};
use tessera_settings::LanguagePreference;

fn setup_temp_config(
    content: &str,
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    AppConfig,
    Vec<ConfigDiagnostic>,
) {
    let dir = tempfile::tempdir().expect("tempdir creation");
    let path = dir.path().join("config.yml");
    fs::write(&path, content).expect("write config.yml");
    let (config, diagnostics) = load_config(&path).expect("load_config");
    (dir, path, config, diagnostics)
}

#[test]
fn test_valid_language_auto_roundtrips() {
    for value in ["auto", "AUTO", " auto "] {
        let (_dir, path, config, diagnostics) =
            setup_temp_config(&format!("language: {value:?}\n"));

        assert!(
            diagnostics.is_empty(),
            "Valid language 'auto' variant {value:?} must produce zero diagnostics: {diagnostics:?}"
        );
        assert_eq!(config.language(), LanguagePreference::Auto);
        assert_eq!(config.language().locale(), None);

        // Effective locale passes through to env
        let resolved = requested_locale_from(LocaleSources {
            tessera_lang: None,
            language: config.language().locale(),
            system: &["pt-BR".into()],
        });
        assert_eq!(resolved, "pt-BR");

        // Roundtrip save and reload
        save_config(&path, &config).expect("save_config");
        let (reloaded, reloaded_diags) = load_config(&path).expect("load_config reloaded");
        assert!(reloaded_diags.is_empty());
        assert_eq!(reloaded.language(), LanguagePreference::Auto);
    }
}

#[test]
fn test_valid_language_en_roundtrips() {
    let (_dir, path, config, diagnostics) =
        setup_temp_config("language: en\nmouse-follows-focus: true\n");

    assert!(
        diagnostics.is_empty(),
        "Valid language 'en' must produce zero diagnostics: {diagnostics:?}"
    );
    assert_eq!(config.language(), LanguagePreference::Locale("en"));
    assert_eq!(config.language().locale(), Some("en"));

    let resolved = requested_locale_from(LocaleSources {
        tessera_lang: None,
        language: config.language().locale(),
        system: &["pt_BR.UTF-8".into()],
    });
    assert_eq!(resolved, "en", "language: en outranks LANG");

    save_config(&path, &config).expect("save_config");
    let saved_raw = fs::read_to_string(&path).expect("read saved");
    assert!(saved_raw.contains("language: en"));

    let (reloaded, reloaded_diags) = load_config(&path).expect("load_config reloaded");
    assert!(reloaded_diags.is_empty());
    assert_eq!(reloaded.language(), LanguagePreference::Locale("en"));
}

#[test]
fn test_valid_language_pt_br_roundtrips() {
    let (_dir, path, config, diagnostics) =
        setup_temp_config("language: pt-BR\nmouse-follows-focus: true\n");

    assert!(
        diagnostics.is_empty(),
        "Valid language 'pt-BR' must produce zero diagnostics: {diagnostics:?}"
    );
    assert_eq!(config.language(), LanguagePreference::Locale("pt-BR"));
    assert_eq!(config.language().locale(), Some("pt-BR"));

    let resolved = requested_locale_from(LocaleSources {
        tessera_lang: None,
        language: config.language().locale(),
        system: &["en_US.UTF-8".into()],
    });
    assert_eq!(resolved, "pt-BR", "language: pt-BR outranks LANG");

    save_config(&path, &config).expect("save_config");
    let saved_raw = fs::read_to_string(&path).expect("read saved");
    assert!(saved_raw.contains("language: pt-BR"));

    let (reloaded, reloaded_diags) = load_config(&path).expect("load_config reloaded");
    assert!(reloaded_diags.is_empty());
    assert_eq!(reloaded.language(), LanguagePreference::Locale("pt-BR"));
}

#[test]
fn test_regional_variant_collapse_pt() {
    // Regional variants: pt* -> pt-BR
    for variant in ["pt", "pt-PT", "pt-AO", "pt_MZ.UTF-8"] {
        let (_dir, _path, config, diagnostics) =
            setup_temp_config(&format!("language: {variant}\n"));

        assert!(
            diagnostics.is_empty(),
            "Variant {variant} should be recognized as pt-BR locale: {diagnostics:?}"
        );
        assert_eq!(
            config.language(),
            LanguagePreference::Locale("pt-BR"),
            "Variant {variant} must collapse to pt-BR"
        );
        assert_eq!(config.language().locale(), Some("pt-BR"));

        let resolved = requested_locale_from(LocaleSources {
            tessera_lang: None,
            language: config.language().locale(),
            system: &["en".into()],
        });
        assert_eq!(resolved, "pt-BR");
    }
}

#[test]
fn test_regional_variant_collapse_en() {
    // Regional variants: en* -> en
    for variant in ["en", "en-US", "en-GB", "en_CA.UTF-8", "en-AU"] {
        let (_dir, _path, config, diagnostics) =
            setup_temp_config(&format!("language: {variant}\n"));

        assert!(
            diagnostics.is_empty(),
            "Variant {variant} should be recognized as en locale: {diagnostics:?}"
        );
        assert_eq!(
            config.language(),
            LanguagePreference::Locale("en"),
            "Variant {variant} must collapse to en"
        );
        assert_eq!(config.language().locale(), Some("en"));

        let resolved = requested_locale_from(LocaleSources {
            tessera_lang: None,
            language: config.language().locale(),
            system: &["pt_BR.UTF-8".into()],
        });
        assert_eq!(resolved, "en");
    }
}

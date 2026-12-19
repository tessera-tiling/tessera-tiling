// SPDX-License-Identifier: GPL-3.0-or-later
//! The `language` preference: `auto` by default, lenient `auto` spelling,
//! shipped locales accepted and blank values left as written.

use std::fs;

use tessera_config::{AppConfig, load_config, save_config};
use tessera_settings::LanguagePreference;

/// `language` defaults to `auto`; `auto` (any case) and every shipped locale
/// are accepted without a diagnostic.
#[test]
fn the_language_defaults_to_auto_and_shipped_values_are_accepted() {
    assert_eq!(AppConfig::default().language(), LanguagePreference::Auto);
    assert_eq!(AppConfig::default().preferences().unwrap().language, "auto");

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    // Quoted, so YAML keeps the blanks.
    for value in [
        "auto",
        "AUTO",
        " auto ",
        "pt-BR",
        "pt_BR.UTF-8",
        "en",
        "zh-CN",
        "fr_CA",
    ] {
        fs::write(&path, format!("language: {value:?}\n")).unwrap();
        let (_, diagnostics) = load_config(&path).unwrap();
        assert!(
            diagnostics.is_empty(),
            "language: {value:?}: {diagnostics:?}"
        );
    }
}

/// `LanguagePreference::from_value` reads `auto` in any case and with blanks
/// around it, and normalizes a shipped locale; anything else is kept as
/// written.
#[test]
fn the_language_value_reads_auto_leniently() {
    for value in ["auto", "AUTO", "Auto", " auto ", "\tauto\n"] {
        assert_eq!(
            LanguagePreference::from_value(value),
            LanguagePreference::Auto,
            "{value:?}"
        );
    }
    assert_eq!(
        LanguagePreference::from_value("pt_BR.UTF-8"),
        LanguagePreference::Locale("pt-BR")
    );
    assert_eq!(
        LanguagePreference::from_value(" autox "),
        LanguagePreference::Unknown(" autox ".to_owned())
    );
}

/// A blank `language` (empty or only spaces) is the chain's "not set", like a
/// blank link: it reads as `auto` without a diagnostic, and the file keeps it
/// as the user wrote it through a save of another preference.
#[test]
fn a_blank_language_reads_as_auto_without_a_diagnostic_and_stays_as_written() {
    for blank in ["", "   "] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.yml");
        fs::write(
            &path,
            format!("language: {blank:?}\nmouse-follows-focus: true\n"),
        )
        .unwrap();

        let (config, diagnostics) = load_config(&path).unwrap();
        assert!(
            diagnostics.is_empty(),
            "language: {blank:?}: {diagnostics:?}"
        );
        assert_eq!(config.language(), LanguagePreference::Auto, "{blank:?}");
        assert_eq!(config.language().locale(), None, "{blank:?}");

        let mut edited = config.clone();
        let mut preferences = edited.preferences().unwrap();
        preferences.mouse_follows_focus = false;
        edited.set_preferences(&preferences).unwrap();
        save_config(&path, &edited).unwrap();

        let saved = fs::read_to_string(&path).unwrap();
        assert!(
            saved.contains(&format!("language: {blank:?}\n")),
            "{blank:?} is written back as it was: {saved}"
        );
        let (reloaded, diagnostics) = load_config(&path).unwrap();
        assert_eq!(reloaded.preferences().unwrap().language, blank, "{saved}");
        assert_eq!(reloaded.language(), LanguagePreference::Auto);
        assert!(diagnostics.is_empty(), "{blank:?}: {diagnostics:?}");
    }
}

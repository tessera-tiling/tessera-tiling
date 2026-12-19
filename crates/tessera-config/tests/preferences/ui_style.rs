// SPDX-License-Identifier: GPL-3.0-or-later
//! `ui-style` is a preference: the user picks the look of the interface.
//!
//! `auto` (the default) lets the session choose its best available provider
//! (libadwaita or GTK, Qt on Qt desktops, or a native provider); a provider name
//! asks for that provider. A value this build does not know is reported, kept
//! verbatim and read as `auto`, like an unknown `language`.

use std::fs;

use crate::support::TempConfig;

use tessera_config::{
    AppConfig, CONFIG_KEYS, ConfigDiagnostic, RawValue, ValueType, is_known_key, is_preference_key,
    json_schema, load_config, save_config,
};
use tessera_settings::UiStyle;

fn load_text(text: &str) -> (AppConfig, Vec<ConfigDiagnostic>) {
    TempConfig::with(text).load()
}

#[test]
fn ui_style_is_a_declared_preference_defaulting_to_auto() {
    let entry = CONFIG_KEYS
        .iter()
        .find(|key| key.key == "ui-style")
        .expect("CONFIG_KEYS declares ui-style");
    assert_eq!(entry.default, Some("auto"));
    assert!(matches!(entry.value, ValueType::Enum(variants) if variants.contains(&"auto")));
    assert!(is_preference_key("ui-style"));
    assert!(!is_known_key("ui-style"));

    let schema: serde_json::Value = serde_json::from_str(&json_schema()).expect("JSON schema");
    assert!(
        schema["properties"].get("ui-style").is_some(),
        "the JSON schema declares ui-style"
    );
}

#[test]
fn every_value_parses_and_the_choice_round_trips_through_a_save() {
    let &ValueType::Enum(spellings) = &CONFIG_KEYS
        .iter()
        .find(|key| key.key == "ui-style")
        .expect("CONFIG_KEYS declares ui-style")
        .value
    else {
        panic!("ui-style is a choice");
    };
    // The wire spellings of the providers that exist; an earlier `win32` is read as auto.
    assert_eq!(
        spellings,
        ["auto", "gtk", "adwaita", "qt", "appkit", "winui", "iced"]
    );
    for &text in spellings {
        let style = UiStyle::new(text);
        assert_eq!(style.as_str(), text);
        let dir = tempfile::tempdir().expect("temporary directory");
        let path = dir.path().join("config.yml");
        fs::write(&path, "future-setting: kept\n").expect("write config");
        let (mut config, _) = load_config(&path).expect("the file loads");

        let mut preferences = config.preferences().expect("preferences");
        preferences.ui_style = style.clone();
        config.set_preferences(&preferences).expect("set");
        save_config(&path, &config).expect("save");

        let written = fs::read_to_string(&path).expect("read the saved file");
        // The default is not written for a key the file never had.
        let line_written = written
            .lines()
            .any(|line| line == format!("ui-style: {text}"));
        assert_eq!(line_written, style != UiStyle::AUTO, "{written}");
        let (reloaded, diagnostics) = load_config(&path).expect("reload");
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| diagnostic.field.as_deref() != Some("ui-style")),
            "{diagnostics:?}"
        );
        assert_eq!(reloaded.preferences().expect("preferences").ui_style, style);
        assert!(written.contains("future-setting: kept"), "{written}");
    }
}

#[test]
fn a_file_written_by_an_older_build_still_reads() {
    let (config, diagnostics) = load_text("ui-style: adwaita\n");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        config.preferences().unwrap().ui_style,
        UiStyle::new("adwaita")
    );
}

#[test]
fn an_unknown_value_is_reported_kept_and_read_as_auto() {
    for (yaml, value) in [
        ("ui-style: fancy\n", RawValue::String("fancy".to_owned())),
        ("ui-style: true\n", RawValue::Bool(true)),
    ] {
        let (config, diagnostics) = load_text(yaml);
        let fields: Vec<_> = diagnostics
            .iter()
            .map(|diagnostic| diagnostic.field.as_deref())
            .collect();
        assert_eq!(fields, [Some("ui-style")], "{yaml:?}");
        assert_eq!(config.extra.get("ui-style"), Some(&value), "{yaml:?}");
        assert_eq!(config.preferences().unwrap().ui_style, UiStyle::AUTO);
    }
}

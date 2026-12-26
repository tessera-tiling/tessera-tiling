// SPDX-License-Identifier: GPL-3.0-or-later
//! A choice preference with a value this build does not know behaves like an
//! unknown `language`: the load goes on, the value is reported with a
//! localized diagnostic, read as the default, and kept in the file.

use std::fs;

use crate::support::TempConfig;

use tessera_config::{AppConfig, ConfigDiagnostic, RawValue, load_config, save_config};
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::{NotificationStyle, Preferences};

const UNKNOWN_CHOICE_ID: &str = "error-config-unknown-preference-value";

/// The choice preferences read leniently.
const CHOICES: [&str; 5] = [
    "window-decorations",
    "notification-style",
    "overflow-policy",
    "ui-style",
    "theme",
];

fn load(
    text: &str,
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    AppConfig,
    Vec<ConfigDiagnostic>,
) {
    let temp = TempConfig::with(text);
    let (config, diagnostics) = temp.load();
    (temp.dir, temp.path, config, diagnostics)
}

#[test]
fn an_unknown_choice_is_reported_read_as_the_default_and_kept() {
    for key in CHOICES {
        let (_dir, path, mut config, diagnostics) =
            load(&format!("{key}: future\nwindow-resize-step: 10\n"));

        assert_eq!(
            diagnostics,
            [ConfigDiagnostic {
                code: UNKNOWN_CHOICE_ID.to_owned(),
                field: Some(key.to_owned()),
                detail: "future".to_owned(),
                args: Vec::new(),
            }],
            "{key}"
        );
        assert_eq!(
            config.preferences().unwrap(),
            Preferences {
                window_resize_step: 10.0,
                ..Preferences::default()
            }
        );

        // Saving another change leaves the value as the user wrote it.
        let mut prefs = config.preferences().unwrap();
        prefs.mouse_follows_focus = true;
        config.set_preferences(&prefs).unwrap();
        save_config(&path, &config).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(
            saved.contains(&format!("{key}: future\n")),
            "{key}: {saved}"
        );
        let (reloaded, diagnostics) = load_config(&path).unwrap();
        assert_eq!(reloaded.extra[key], RawValue::String("future".into()));
        assert_eq!(diagnostics.len(), 1, "{key}: {diagnostics:?}");
    }
}

#[test]
fn choosing_a_value_replaces_the_unknown_one() {
    let (_dir, _path, mut config, _) = load("notification-style: future\n");

    let mut prefs = config.preferences().unwrap();
    prefs.notification_style = NotificationStyle::Hud;
    config.set_preferences(&prefs).unwrap();

    assert_eq!(
        config.extra["notification-style"],
        RawValue::String("hud".into())
    );
}

#[test]
fn a_choice_of_the_wrong_type_is_reported_read_as_the_default_and_kept() {
    // The string preference `language` reads the same way as the choices.
    for key in CHOICES.into_iter().chain(["language"]) {
        for (value, stored, detail) in [
            ("true", RawValue::Bool(true), "true"),
            ("3", RawValue::Integer(3), "3"),
            (
                "[pt-BR]",
                RawValue::Sequence(vec![RawValue::String("pt-BR".into())]),
                "[\"pt-BR\"]",
            ),
            ("null", RawValue::Null, "null"),
        ] {
            let (_dir, path, mut config, diagnostics) =
                load(&format!("{key}: {value}\nwindow-resize-step: 10\n"));

            assert_eq!(
                diagnostics,
                [ConfigDiagnostic {
                    code: UNKNOWN_CHOICE_ID.to_owned(),
                    field: Some(key.to_owned()),
                    detail: detail.to_owned(),
                    args: Vec::new(),
                }],
                "{key}: {value}"
            );
            assert_eq!(
                config.preferences().unwrap(),
                Preferences {
                    window_resize_step: 10.0,
                    ..Preferences::default()
                },
                "{key}: {value}"
            );

            // Saving another change leaves the value as the user wrote it.
            let mut prefs = config.preferences().unwrap();
            prefs.mouse_follows_focus = true;
            config.set_preferences(&prefs).unwrap();
            save_config(&path, &config).unwrap();
            let (reloaded, diagnostics) = load_config(&path).unwrap();
            assert_eq!(reloaded.extra[key], stored, "{key}: {value}");
            assert_eq!(diagnostics.len(), 1, "{key}: {value}: {diagnostics:?}");
        }
    }
}

#[test]
fn a_typed_preference_of_the_wrong_type_still_fails_the_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    for text in [
        "mouse-swaps-windows: 'true'",
        "window-resize-step: '5'",
        "focus-follows-mouse: null",
    ] {
        fs::write(&path, format!("{text}\n")).unwrap();
        assert!(load_config(&path).is_err(), "{text}");
    }
}

#[test]
fn the_unknown_choice_id_exists_in_every_locale() {
    for locale in shipped_locales() {
        let text = Localizer::with_locale(locale).text(UNKNOWN_CHOICE_ID);
        assert_ne!(text, UNKNOWN_CHOICE_ID, "missing in {locale}");
        assert!(!text.trim().is_empty(), "empty in {locale}");
    }
    assert_ne!(
        Localizer::with_locale("en").text(UNKNOWN_CHOICE_ID),
        Localizer::with_locale("pt-BR").text(UNKNOWN_CHOICE_ID)
    );
}

/// A number outside its range would stop the start of Tessera if the load refused it.
#[test]
fn a_resize_step_outside_its_range_is_reported_read_as_the_default_and_kept() {
    for step in ["0", "0.5", "-5", "100.5", "150"] {
        let (_dir, path, mut config, diagnostics) = load(&format!("window-resize-step: {step}\n"));

        assert_eq!(
            diagnostics,
            [ConfigDiagnostic {
                code: UNKNOWN_CHOICE_ID.to_owned(),
                field: Some("window-resize-step".to_owned()),
                detail: step.to_owned(),
                args: Vec::new(),
            }],
            "{step}"
        );
        let mut preferences = config.preferences().unwrap();
        assert_eq!(preferences, Preferences::default(), "{step}");

        preferences.mouse_follows_focus = true;
        config.set_preferences(&preferences).unwrap();
        save_config(&path, &config).unwrap();
        let saved = fs::read_to_string(&path).unwrap();
        assert!(
            saved.contains(&format!("window-resize-step: {step}\n")),
            "{saved}"
        );
    }
}

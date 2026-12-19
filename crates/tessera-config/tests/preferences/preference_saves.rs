// SPDX-License-Identifier: GPL-3.0-or-later
//! A preference save writes only what the user wrote or changed.
//!
//! `AppConfig::set_preferences` receives the whole typed `Preferences`, but the
//! file must not grow every preference key, and a key the user wrote keeps its
//! spelling while its value is unchanged (`CONVENTIONS.md`, *Configuration
//! preference storage*).

use std::fs;

use crate::support::TempConfig;

use tessera_config::{AppConfig, PREFERENCE_KEYS, RawValue, load_config, save_config};
use tessera_settings::NotificationStyle;

const SOURCE: &str = "window-resize-step: 10\nmouse-follows-focus: yes\nlanguage: pt\nfuture-key: {nested: [1, two]}\n";

fn load(text: &str) -> (tempfile::TempDir, std::path::PathBuf, AppConfig) {
    let temp = TempConfig::with(text);
    let (config, _) = temp.load();
    (temp.dir, temp.path, config)
}

fn preference_keys_in(config: &AppConfig) -> Vec<&str> {
    PREFERENCE_KEYS
        .iter()
        .copied()
        .filter(|key| config.extra.contains_key(*key))
        .collect()
}

/// The review scenario: changing one preference keeps the stored spelling of
/// the others and adds no key the user never wrote.
#[test]
fn a_preference_save_keeps_the_stored_spellings_and_adds_no_other_key() {
    let (_dir, path, mut config) = load(SOURCE);
    let stored = config.extra.clone();

    let mut prefs = config.preferences().unwrap();
    prefs.notification_style = NotificationStyle::Hud;
    config.set_preferences(&prefs).unwrap();

    assert_eq!(
        preference_keys_in(&config),
        [
            "window-resize-step",
            "mouse-follows-focus",
            "language",
            "notification-style",
        ],
        "only the keys in the file plus the changed one: {:?}",
        config.extra
    );
    for key in ["window-resize-step", "mouse-follows-focus", "language"] {
        assert_eq!(config.extra[key], stored[key], "{key} was rewritten");
    }
    assert_eq!(
        config.extra["notification-style"],
        RawValue::String("hud".into())
    );

    save_config(&path, &config).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("window-resize-step: 10\n"), "{saved}");
    assert!(!saved.contains("10.0"), "{saved}");
    assert!(saved.contains("language: pt\n"), "{saved}");
    assert!(saved.contains("notification-style: hud\n"), "{saved}");
    for key in PREFERENCE_KEYS {
        if ![
            "window-resize-step",
            "mouse-follows-focus",
            "language",
            "notification-style",
        ]
        .contains(&key)
        {
            assert!(!saved.contains(&format!("{key}:")), "{key} added: {saved}");
        }
    }
    let reloaded = load_config(&path).unwrap().0;
    assert_eq!(reloaded.preferences().unwrap(), prefs);
}

/// A key already in the file is written when the user sets it to its default:
/// what the file says must follow the choice.
#[test]
fn changing_a_present_key_to_its_default_writes_it() {
    let (_dir, _path, mut config) =
        load("notification-style: hud\nwindow-resize-step: 7\nper-workspace-layouts: false\n");

    let mut prefs = config.preferences().unwrap();
    prefs.notification_style = NotificationStyle::System;
    prefs.window_resize_step = 5.0;
    config.set_preferences(&prefs).unwrap();

    assert_eq!(
        config.extra["notification-style"],
        RawValue::String("system".into())
    );
    assert_eq!(config.extra["window-resize-step"], RawValue::Float(5.0));
    // An explicit `false` the user wrote stays, though nothing changed it.
    assert_eq!(config.extra["per-workspace-layouts"], RawValue::Bool(false));
    assert_eq!(config.preferences().unwrap(), prefs);
}

/// An absent key that stays at its default stays absent, so a default that
/// changes later (as `per-workspace-layouts` did) reaches the file; a key set
/// away from its default is written.
#[test]
fn an_absent_key_is_written_only_when_it_leaves_its_default() {
    let (_dir, _path, mut config) = load("tiling-enabled: true\n");

    let mut prefs = config.preferences().unwrap();
    assert!(prefs.per_workspace_layouts);
    config.set_preferences(&prefs).unwrap();
    assert!(preference_keys_in(&config).is_empty(), "{:?}", config.extra);

    prefs.per_workspace_layouts = false;
    config.set_preferences(&prefs).unwrap();
    assert_eq!(preference_keys_in(&config), ["per-workspace-layouts"]);
    assert_eq!(config.extra["per-workspace-layouts"], RawValue::Bool(false));
}

/// Keys Tessera does not know survive a preference save untouched.
#[test]
fn unknown_keys_survive_a_preference_save() {
    let (_dir, path, mut config) = load(SOURCE);
    let future = config.extra["future-key"].clone();

    let mut prefs = config.preferences().unwrap();
    prefs.mouse_follows_focus = false;
    config.set_preferences(&prefs).unwrap();
    save_config(&path, &config).unwrap();

    let reloaded = load_config(&path).unwrap().0;
    assert_eq!(reloaded.extra["future-key"], future);
    assert_eq!(reloaded.extra["mouse-follows-focus"], RawValue::Bool(false));
}

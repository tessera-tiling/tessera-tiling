// SPDX-License-Identifier: GPL-3.0-or-later
//! The `window-decorations` preference: `keep` (the default)
//! leaves every window decorated; `hide-tiled` hides the title bar and the
//! border of the tiled windows, while floating windows keep theirs.

use std::fs;

use tessera_config::{CONFIG_KEYS, KeyKind, RawValue, ValueType, load_config, save_config};
use tessera_settings::WindowDecorations;

#[test]
fn window_decorations_defaults_to_keep() {
    let key = CONFIG_KEYS
        .iter()
        .find(|key| key.key == "window-decorations")
        .expect("window-decorations is a declared configuration key");
    assert_eq!(key.kind, KeyKind::Preference);
    assert_eq!(key.value, ValueType::Enum(&["keep", "hide-tiled"]));
    assert_eq!(key.default, Some("keep"));
}

#[test]
fn window_decorations_parses_keep_and_hide_tiled() {
    for (style, expected) in [
        ("keep", WindowDecorations::Keep),
        ("hide-tiled", WindowDecorations::HideTiled),
    ] {
        let dir = tempfile::tempdir().expect("temporary directory");
        let path = dir.path().join("config.yml");
        fs::write(&path, format!("window-decorations: {style}\n")).expect("write config");

        let (config, diagnostics) = load_config(&path).expect("load config");
        assert!(
            diagnostics.is_empty(),
            "unexpected diagnostics: {diagnostics:?}"
        );
        assert_eq!(
            config
                .preferences()
                .expect("parse preferences")
                .window_decorations,
            expected
        );
    }
}

/// A value of the wrong type, like an unknown string, is reported and read
/// as the default (`tests/preferences/unknown_choices.rs`); the load goes on.
#[test]
fn an_invalid_window_decorations_reads_as_the_default_while_loading() {
    for yaml in ["window-decorations: 1\n", "window-decorations: true\n"] {
        let dir = tempfile::tempdir().expect("temporary directory");
        let path = dir.path().join("config.yml");
        fs::write(&path, yaml).expect("write config");

        let (config, diagnostics) = load_config(&path).expect("the load goes on");
        assert_eq!(diagnostics.len(), 1, "{yaml:?}: {diagnostics:?}");
        assert_eq!(
            config
                .preferences()
                .expect("preferences")
                .window_decorations,
            WindowDecorations::default(),
            "{yaml:?}"
        );
    }
}

#[test]
fn window_decorations_round_trips_without_dropping_unknown_fields() {
    for style in [WindowDecorations::HideTiled, WindowDecorations::Keep] {
        let dir = tempfile::tempdir().expect("temporary directory");
        let path = dir.path().join("config.yml");
        fs::write(&path, "window-decorations: keep\nfuture-setting: kept\n").expect("write config");

        let (mut config, _) = load_config(&path).expect("load config");
        let mut preferences = config.preferences().expect("parse preferences");
        preferences.window_decorations = style;
        config
            .set_preferences(&preferences)
            .expect("update preferences");
        save_config(&path, &config).expect("save config");

        let (reloaded, _) = load_config(&path).expect("reload config");
        assert_eq!(
            reloaded
                .preferences()
                .expect("parse preferences")
                .window_decorations,
            style
        );
        assert_eq!(
            reloaded.extra.get("future-setting"),
            Some(&RawValue::String("kept".to_owned()))
        );
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs;

use crate::support::TempDir;

use tessera_config::{RawValue, load_config, save_config};
use tessera_settings::NotificationStyle;

#[test]
fn notification_style_parses_system_and_hud() {
    for (style, expected) in [
        ("system", NotificationStyle::System),
        ("hud", NotificationStyle::Hud),
    ] {
        let temp = TempDir::new("notification-style");
        let path = temp.join("config.yml");
        fs::write(&path, format!("notification-style: {style}\n")).expect("write config");

        let (config, diagnostics) = load_config(&path).expect("load config");
        assert!(
            diagnostics.is_empty(),
            "unexpected diagnostics: {diagnostics:?}"
        );
        assert_eq!(
            config
                .preferences()
                .expect("parse preferences")
                .notification_style,
            expected
        );
    }
}

/// A value of the wrong type, like an unknown string, is reported and read
/// as the default (`tests/preferences/unknown_choices.rs`); the load goes on.
#[test]
fn invalid_notification_style_reads_as_the_default_while_loading() {
    for yaml in ["notification-style: 42\n", "notification-style: true\n"] {
        let temp = TempDir::new("notification-style");
        let path = temp.join("config.yml");
        fs::write(&path, yaml).expect("write config");

        let (config, diagnostics) = load_config(&path).expect("the load goes on");
        assert_eq!(diagnostics.len(), 1, "{yaml:?}: {diagnostics:?}");
        assert_eq!(
            config
                .preferences()
                .expect("preferences")
                .notification_style,
            tessera_settings::NotificationStyle::default(),
            "{yaml:?}"
        );
    }
}

#[test]
fn notification_style_round_trips_without_dropping_unknown_fields() {
    for style in [NotificationStyle::System, NotificationStyle::Hud] {
        let temp = TempDir::new("notification-style");
        let path = temp.join("config.yml");
        fs::write(
            &path,
            "notification-style: system\nfuture-setting:\n  enabled: true\n  label: retained\n",
        )
        .expect("write initial config");

        let (mut config, _) = load_config(&path).expect("load initial config");
        let mut preferences = config.preferences().expect("parse preferences");
        preferences.notification_style = style;
        config
            .set_preferences(&preferences)
            .expect("update preferences");
        save_config(&path, &config).expect("save config");

        let (reloaded, _) = load_config(&path).expect("reload config");
        assert_eq!(
            reloaded
                .preferences()
                .expect("parse reloaded preferences")
                .notification_style,
            style
        );
        assert_eq!(
            reloaded.extra.get("future-setting"),
            Some(&RawValue::Mapping(std::collections::BTreeMap::from([
                ("enabled".to_owned(), RawValue::Bool(true)),
                ("label".to_owned(), RawValue::String("retained".to_owned())),
            ])))
        );
    }
}

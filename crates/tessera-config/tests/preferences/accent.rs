// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support::TempConfig;

use tessera_config::{ConfigDiagnostic, RawValue, is_known_key, save_config};

const UNKNOWN_CHOICE_ID: &str = "error-config-unknown-preference-value";

#[test]
fn omitted_keys_default_to_following_the_system_accent() {
    let (config, diagnostics) = TempConfig::with("window-resize-step: 10\n").load();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let preferences = config.preferences().unwrap();
    assert!(preferences.accent_follow);
    assert_eq!(preferences.accent_color, "");
    assert_eq!(preferences.accent_override(), None);
    assert!(
        !is_known_key("accent-color"),
        "stored as a preference, not a setting"
    );
}

#[test]
fn a_valid_colour_with_follow_off_is_the_override() {
    let (config, diagnostics) =
        TempConfig::with("accent-follow: false\naccent-color: \"#336699\"\n").load();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        config.preferences().unwrap().accent_override(),
        Some([0x33, 0x66, 0x99])
    );
}

#[test]
fn an_invalid_colour_is_reported_read_as_empty_and_kept() {
    for bad in ["blue", "#369", "#33669g", "42"] {
        let temp = TempConfig::with(&format!(
            "accent-follow: false\naccent-color: \"{bad}\"\nwindow-resize-step: 10\n"
        ));
        let (config, diagnostics) = temp.load();
        assert_eq!(
            diagnostics,
            [ConfigDiagnostic {
                code: UNKNOWN_CHOICE_ID.to_owned(),
                field: Some("accent-color".to_owned()),
                detail: bad.to_owned(),
                args: Vec::new(),
            }],
            "{bad}"
        );
        let preferences = config.preferences().unwrap();
        assert_eq!(preferences.accent_color, "", "{bad}");
        assert_eq!(preferences.accent_override(), None, "{bad}");

        save_config(&temp.path, &config).unwrap();
        let (reloaded, _) = temp.load();
        assert_eq!(
            reloaded.extra["accent-color"],
            RawValue::String(bad.to_owned()),
            "kept verbatim"
        );
    }
}

#[test]
fn turning_follow_back_on_keeps_the_stored_colour() {
    let (mut config, _) =
        TempConfig::with("accent-follow: false\naccent-color: \"#336699\"\n").load();
    let mut preferences = config.preferences().unwrap();
    preferences.accent_follow = true;
    config.set_preferences(&preferences).unwrap();
    let after = config.preferences().unwrap();
    assert_eq!(after.accent_override(), None);
    assert_eq!(after.accent_color, "#336699");
}

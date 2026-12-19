// SPDX-License-Identifier: GPL-3.0-or-later
//! The configured bindings reach the shared chord parser, and its typed error
//! surfaces as a configuration parse error. The grammar itself is tested in
//! `tessera-settings`.

use tessera_config::bindings::parse_chord;
use tessera_config::{ConfigError, InvalidReason, KeyBinding};

#[test]
fn an_invalid_chord_is_a_typed_invalid_value_error() {
    let binding = KeyBinding {
        modifier: "hyper".into(),
        key: "a".into(),
    };
    assert!(matches!(
        parse_chord(&binding),
        Err(ConfigError::Invalid {
            reason: InvalidReason::ChordUnknownGroup { group },
            ..
        }) if group == "hyper"
    ));
}

#[test]
fn config_chords_keep_platform_key_names_outside_neutral_vocabulary() {
    for (key, normalized) in [
        ("XF86AudioPlay", "xf86audioplay"),
        ("Super_L", "super_l"),
        ("f36", "f36"),
    ] {
        let binding = KeyBinding {
            modifier: "alt".into(),
            key: key.into(),
        };
        assert_eq!(parse_chord(&binding).unwrap().key, normalized);
    }
}

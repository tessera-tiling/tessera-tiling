// SPDX-License-Identifier: GPL-3.0-or-later
//! `parse_chord` reports the failing cause as a variant, not as prose.

use tessera_settings::shortcuts::{KeyBinding, parse_chord};

use tessera_core::actions::chord::{ChordError, parse_shortcut_chord};

fn binding(modifier: &str, key: &str) -> KeyBinding {
    KeyBinding {
        modifier: modifier.into(),
        key: key.into(),
    }
}

#[test]
fn parse_chord_reports_the_cause_as_a_variant() {
    assert_eq!(
        parse_chord(&binding("ctrl+control", "k")),
        Err(ChordError::DuplicateModifier("control".into()))
    );
    assert_eq!(
        parse_chord(&binding("ctrl", "")),
        Err(ChordError::UnknownKey(String::new()))
    );
    assert_eq!(
        parse_chord(&binding(" ", "k")),
        Err(ChordError::MissingModifier("k".into()))
    );
    assert_eq!(
        parse_chord(&binding("ctrl+", "k")),
        Err(ChordError::UnknownModifier(String::new()))
    );
    assert_eq!(
        parse_chord(&binding("hyper", "k")),
        Err(ChordError::UnknownModifier("hyper".into()))
    );
    assert_eq!(
        parse_chord(&binding("+shift", "a")),
        Err(ChordError::UnknownModifier(String::new()))
    );
    assert_eq!(
        parse_chord(&binding("mod1", "  ")),
        Err(ChordError::UnknownKey(String::new()))
    );
}

#[test]
fn parse_shortcut_chord_rejects_modifier_alias_as_key() {
    for chord in [
        "ctrl+alt+ctrl",
        "ctrl+alt+control",
        "ctrl+alt+alt",
        "ctrl+alt+option",
    ] {
        assert_eq!(
            parse_shortcut_chord(chord),
            Err(ChordError::UnknownKey(String::new())),
            "{chord}"
        );
    }
}

#[test]
fn key_names_are_neutral_and_lowercase() {
    use tessera_core::actions::keys::{accelerator_key, neutral_key};
    for (raw, expected) in [
        ("Enter", "return"),
        ("ESC", "escape"),
        (" , ", "comma"),
        ("J", "j"),
    ] {
        assert_eq!(neutral_key(raw), expected, "{raw}");
    }
    assert_eq!(accelerator_key("f5").as_deref(), Some("F5"));
    assert_eq!(accelerator_key("f36"), None);
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Chord parsing and `<Primary>` accelerator resolution of the shortcut settings.

use tessera_settings::shortcuts::{KeyBinding, parse_chord};

use tessera_core::actions::chord::{
    ModifierGroup, ParsedChord, PrimaryModifier, parse_shortcut_accelerator,
};

fn binding(modifier: &str, key: &str) -> KeyBinding {
    KeyBinding {
        modifier: modifier.into(),
        key: key.into(),
    }
}

fn modifiers(accelerator: &str, primary: PrimaryModifier) -> Option<Vec<String>> {
    parse_shortcut_accelerator(accelerator, primary)
        .ok()
        .map(|(_, modifiers)| modifiers)
}

#[test]
fn single_group_and_key() {
    assert_eq!(
        parse_chord(&binding("mod1", "space")).unwrap(),
        ParsedChord {
            groups: vec![ModifierGroup::Mod1],
            key: "space".into(),
        }
    );
}

#[test]
fn combined_groups_keep_order() {
    let chord = parse_chord(&binding("mod1+shift", "a")).unwrap();
    assert_eq!(
        chord.groups,
        vec![ModifierGroup::Mod1, ModifierGroup::Shift]
    );
    assert_eq!(chord.key, "a");
}

#[test]
fn every_group_spelling_resolves() {
    for (raw, expected) in [
        ("Mod2", ModifierGroup::Mod2),
        ("mod3", ModifierGroup::Mod3),
        ("MOD4", ModifierGroup::Mod4),
        ("shift", ModifierGroup::Shift),
        ("ctrl", ModifierGroup::Control),
        ("control", ModifierGroup::Control),
        ("option", ModifierGroup::Alt),
        ("alt", ModifierGroup::Alt),
        ("command", ModifierGroup::Super),
        ("super", ModifierGroup::Super),
    ] {
        assert_eq!(
            parse_chord(&binding(raw, "x")).unwrap().groups,
            vec![expected],
            "group {raw}"
        );
    }
}

#[test]
fn key_names_are_neutral_and_lowercase() {
    for (raw, expected) in [
        ("return", "return"),
        ("Enter", "return"),
        ("esc", "escape"),
        ("Escape", "escape"),
        ("Space", "space"),
        ("Left", "left"),
        ("RIGHT", "right"),
        ("up", "up"),
        ("down", "down"),
        ("Tab", "tab"),
        ("BackSpace", "backspace"),
        ("delete", "delete"),
        (",", "comma"),
        (".", "period"),
        ("-", "minus"),
        ("J", "j"),
        ("F5", "f5"),
        ("7", "7"),
    ] {
        assert_eq!(
            parse_chord(&binding("mod1", raw)).unwrap().key,
            expected,
            "key {raw}"
        );
    }
}

#[test]
fn primary_is_the_modifier_the_caller_names() {
    assert_eq!(
        modifiers("<Primary>j", PrimaryModifier::Command),
        Some(vec!["command".to_owned()])
    );
    assert_eq!(
        modifiers("<Primary>j", PrimaryModifier::Control),
        Some(vec!["control".to_owned()])
    );
}

#[test]
fn accelerator_aliases_share_modifier_names_and_case_insensitively() {
    assert_eq!(
        modifiers("<CTRL><OPTION>j", PrimaryModifier::Command),
        Some(vec!["control".to_owned(), "option".to_owned()])
    );
    assert_eq!(
        modifiers("<CTRL><ALT>j", PrimaryModifier::Command),
        Some(vec!["control".to_owned(), "option".to_owned()])
    );
    assert_eq!(modifiers("<Meta><MOD4>j", PrimaryModifier::Command), None);
}
#[test]
fn semantic_aliases_use_settings_names_and_reject_resolved_duplicates() {
    assert_eq!(
        modifiers("<SHIFT><SUPER>j", PrimaryModifier::Control),
        Some(vec!["shift".to_owned(), "command".to_owned()])
    );
    assert_eq!(
        modifiers("<Primary><Super>j", PrimaryModifier::Command),
        None
    );
}

#[test]
fn primary_next_to_the_modifier_it_stands_for_is_a_duplicate() {
    assert_eq!(
        modifiers("<Primary><Control>j", PrimaryModifier::Control),
        None
    );
    assert_eq!(
        modifiers("<Primary><Control>j", PrimaryModifier::Command),
        Some(vec!["command".to_owned(), "control".to_owned()])
    );
}

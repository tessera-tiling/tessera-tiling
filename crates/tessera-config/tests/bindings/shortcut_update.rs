// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcut accelerators become command bindings through `AppConfig::set_shortcut`.

use std::path::Path;

use tessera_config::persistence::decode_config;
use tessera_config::{AppConfig, CommandBinding, ShortcutError, load_config, save_config};
use tessera_core::actions::chord::PrimaryModifier;

fn key_binding(config: &AppConfig, command: &str) -> (String, String) {
    match &config.bindings().unwrap().commands[command] {
        CommandBinding::Key(binding) => (binding.modifier.clone(), binding.key.clone()),
        CommandBinding::Disabled => panic!("{command} should be enabled"),
    }
}

#[test]
fn a_chord_not_matching_a_group_takes_the_first_unallocated_group() {
    let mut config = AppConfig::default();

    config
        .set_shortcut("focus-main", "<Control><Alt>p", PrimaryModifier::Control)
        .unwrap();

    assert_eq!(
        key_binding(&config, "focus-main"),
        ("mod3".into(), "p".into())
    );
    assert_eq!(
        config.bindings().unwrap().mod3,
        Some(vec!["control".into(), "option".into()])
    );
}

#[test]
fn modifier_order_does_not_matter_when_a_group_already_holds_the_chord() {
    let mut config = AppConfig::default();

    config
        .set_shortcut("focus-main", "<Shift><Alt>x", PrimaryModifier::Control)
        .unwrap();

    assert_eq!(
        key_binding(&config, "focus-main"),
        ("mod1".into(), "x".into())
    );
    assert_eq!(config.bindings().unwrap().mod3, None);
}

#[test]
fn a_blank_accelerator_disables_the_command() {
    let mut config = AppConfig::default();

    config
        .set_shortcut("focus-main", "   ", PrimaryModifier::Control)
        .unwrap();

    assert!(matches!(
        config.bindings().unwrap().commands["focus-main"],
        CommandBinding::Disabled
    ));
}

#[test]
fn an_invalid_accelerator_is_refused_and_leaves_the_config_unchanged() {
    for accelerator in [
        "no-modifiers-key",
        "<BogusModifier>a",
        "<Control><Alt>",
        "<Control><Alt>invalid_key_name",
        "<Control><Alt>a extra",
        "<Control><Control>a",
        "<Control",
        "<Shift>a",
        "<Shift>A",
    ] {
        let mut config = AppConfig::default();
        let before = config.clone();

        let error = config
            .set_shortcut("focus-main", accelerator, PrimaryModifier::Control)
            .expect_err(accelerator);

        assert!(
            matches!(error, ShortcutError::InvalidAccelerator),
            "{accelerator}: {error:?}"
        );
        assert_eq!(config, before, "{accelerator}");
    }
}

#[test]
fn a_chord_without_a_free_group_is_refused_after_the_accelerator_is_parsed() {
    let mut config = AppConfig::default();
    config
        .set_shortcut("focus-screen-1", "<Super>a", PrimaryModifier::Control)
        .unwrap();
    config
        .set_shortcut(
            "focus-screen-2",
            "<Control><Super>b",
            PrimaryModifier::Control,
        )
        .unwrap();
    let before = config.clone();

    let error = config
        .set_shortcut("focus-main", "<Super><Alt>x", PrimaryModifier::Control)
        .expect_err("no group is free");
    assert!(
        matches!(error, ShortcutError::NoFreeModifierGroup),
        "{error:?}"
    );
    assert_eq!(config, before);

    let error = config
        .set_shortcut(
            "focus-main",
            "<Super><Alt>no-such-key",
            PrimaryModifier::Control,
        )
        .expect_err("the key is invalid");
    assert!(
        matches!(error, ShortcutError::InvalidAccelerator),
        "{error:?}"
    );
}

#[test]
fn a_duplicate_chord_is_refused_before_saving() {
    let mut config = AppConfig::default();
    let before = config.clone();
    // Default has swap-main bound to mod1 + enter (<Alt><Shift>Return); focus-main is mod1 + m.
    let error = config
        .set_shortcut(
            "cycle-layout",
            "<Alt><Shift>Return",
            PrimaryModifier::Control,
        )
        .expect_err("chord already bound to swap-main");
    assert!(
        matches!(&error, ShortcutError::DuplicateChord { command } if command == "swap-main"),
        "{error:?}"
    );
    assert_eq!(config, before);
}

#[test]
fn an_update_keeps_unrelated_bindings_and_unknown_fields() {
    let mut config = AppConfig::default();
    config.extra.insert(
        "future-setting".into(),
        tessera_config::RawValue::String("keep-me".into()),
    );
    let before = config.bindings().unwrap().commands["focus-main"].clone();

    config
        .set_shortcut(
            "cycle-layout",
            "<Control><Shift>q",
            PrimaryModifier::Control,
        )
        .unwrap();

    assert_eq!(
        key_binding(&config, "cycle-layout"),
        ("mod3".into(), "q".into())
    );
    assert!(config.extra.contains_key("future-setting"));
    assert_eq!(config.bindings().unwrap().commands["focus-main"], before);
}

/// A command binding the typed view cannot decode (no `key`, or a non-text
/// `key`) is hidden from `bindings()` but is the user's text: editing another
/// shortcut must neither refuse because a default binding looks removed nor
/// erase the entry from the saved file.
#[test]
fn an_undecodable_binding_survives_a_shortcut_edit_of_another_command() {
    for (command, yaml) in [
        ("command1", "command1: {mod: mod1}\n"),
        ("throw-space-1", "throw-space-1: {mod: mod2, key: 1}\n"),
    ] {
        let (mut config, _) = decode_config(yaml, Path::new("tessera.yml")).unwrap();
        let stored = config.extra[command].clone();

        config
            .set_shortcut("focus-main", "<Control><Alt>p", PrimaryModifier::Control)
            .unwrap_or_else(|error| panic!("{command}: the edit was refused: {error:?}"));

        assert_eq!(config.extra[command], stored, "{command}");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        save_config(&path, &config).unwrap();
        let (reloaded, _) = load_config(&path).unwrap();
        assert_eq!(reloaded.extra[command], stored, "{command} after save");
    }
}

#[test]
fn editing_an_undecodable_command_replaces_its_stored_value() {
    let (mut config, _) =
        decode_config("command1: {mod: mod1}\n", Path::new("tessera.yml")).unwrap();

    config
        .set_shortcut("command1", "<Control><Alt>p", PrimaryModifier::Control)
        .unwrap();

    assert!(matches!(
        config.bindings().unwrap().commands["command1"],
        CommandBinding::Key(_)
    ));
}

/// The key name the reader types and the key name the preferences write name
/// the same key, whichever case or alias the reader used.
#[test]
fn a_typed_key_name_is_canonicalized_the_same_way_the_preferences_write_it() {
    for (typed, canonical) in [
        ("<Alt>enter", "Return"),
        ("<Alt>RETURN", "Return"),
        ("<Alt>esc", "Escape"),
        ("<Alt>f1", "F1"),
        ("<Alt>F12", "F12"),
    ] {
        let mut config = AppConfig::default();
        config
            .set_shortcut("focus-main", typed, PrimaryModifier::Control)
            .unwrap_or_else(|error| panic!("{typed}: {error:?}"));
        assert_eq!(key_binding(&config, "focus-main").1, canonical, "{typed}");
    }
}

/// A modifier group the user defined but no command uses any more is free to
/// carry a new chord.
#[test]
fn a_defined_but_unused_modifier_group_is_reused() {
    let mut config = AppConfig::default();
    let mut bindings = config.bindings().unwrap();
    bindings.mod3 = Some(vec!["control".into(), "option".into()]);
    bindings.mod4 = Some(vec!["control".into(), "command".into()]);
    config.set_bindings(&bindings).unwrap();

    config
        .set_shortcut("focus-main", "<Super><Shift>x", PrimaryModifier::Control)
        .unwrap_or_else(|error| panic!("the orphan group was refused: {error:?}"));

    let (modifier, key) = key_binding(&config, "focus-main");
    assert_eq!(key, "x");
    assert!(
        modifier == "mod3" || modifier == "mod4",
        "the chord landed on {modifier}"
    );
}
/// Composite and case-insensitive modifier groups still reference their slots.
#[test]
fn a_referenced_modifier_group_is_not_rewritten() {
    let (mut config, _) = decode_config(
        "mod3: [control, option]\nmod4: [control, command]\nfocus-cw: {mod: MOD3+shift, key: k}\nfocus-ccw: {mod: Mod4+alt, key: j}\n",
        Path::new("tessera.yml"),
    )
    .unwrap();
    let before = config.clone();

    let error = config
        .set_shortcut("focus-main", "<Super><Shift>x", PrimaryModifier::Control)
        .expect_err("both groups are referenced by other commands");

    assert!(
        matches!(error, ShortcutError::NoFreeModifierGroup),
        "{error:?}"
    );
    assert_eq!(config, before);
}

/// A binding that references an unallocated group still owns that group name.
#[test]
fn an_unallocated_but_referenced_modifier_group_is_not_reused() {
    let (mut config, _) = decode_config(
        "focus-cw: {mod: Mod3, key: k}\nfocus-ccw: {mod: mod4+shift, key: j}\n",
        Path::new("tessera.yml"),
    )
    .unwrap();
    let before = config.clone();

    let error = config
        .set_shortcut("focus-main", "<Super><Shift>x", PrimaryModifier::Control)
        .expect_err("both unallocated group names are referenced by other commands");

    assert!(
        matches!(error, ShortcutError::NoFreeModifierGroup),
        "{error:?}"
    );
    assert_eq!(config, before);
}

#[test]
fn an_unknown_field_of_a_binding_survives_load_edit_and_save() {
    let (mut config, _) = decode_config(
        "shrink-main: {mod: mod1, key: h, future: [true, 2]}\n",
        Path::new("tessera.yml"),
    )
    .unwrap();
    let mut bindings = config.bindings().unwrap();
    assert_eq!(
        bindings.extra["shrink-main"]["future"],
        tessera_config::RawValue::Sequence(vec![
            tessera_config::RawValue::Bool(true),
            tessera_config::RawValue::Integer(2)
        ])
    );
    bindings.commands.insert(
        "shrink-main".into(),
        CommandBinding::Key(tessera_config::KeyBinding {
            modifier: "mod2".into(),
            key: "f12".into(),
        }),
    );
    config.set_bindings(&bindings).unwrap();

    let reloaded = config.bindings().unwrap();
    assert_eq!(
        key_binding(&config, "shrink-main"),
        ("mod2".into(), "f12".into())
    );
    assert!(reloaded.extra["shrink-main"].contains_key("future"));
}

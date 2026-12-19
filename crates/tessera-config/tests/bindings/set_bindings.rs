// SPDX-License-Identifier: GPL-3.0-or-later
//! Reading, overriding and replacing bindings: a malformed binding rejects only
//! its command, duplicates are refused transactionally and a failed update
//! changes neither memory nor disk.

use std::fs;

use crate::support::load_text as load;

use tessera_config::{AppConfig, CommandBinding, RawValue, load_config, save_config};

#[test]
fn malformed_binding_rejects_only_that_command() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    std::fs::write(
        &path,
        "layouts: [tall]\ncycle-layout: {mod: mod1, key: k}\nshrink-main: {mod: mod1, key: 42}\n",
    )
    .unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert_eq!(config.layouts.len(), 1);
    let bindings = config.bindings().unwrap();
    assert!(
        matches!(&bindings.commands["cycle-layout"], CommandBinding::Key(key) if key.key == "k")
    );
    assert!(!bindings.commands.contains_key("shrink-main"));
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("shrink-main"))
    );
    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(reloaded, config);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("shrink-main"))
    );
}

#[test]
fn bindings_override_defaults_disable_and_preserve_extensions() {
    let config = load("mod1: [control, shift]\nmod3: [command, future-mod]\ncycle-layout: false\nshrink-main: {mod: mod3, key: h, future: [true, 2]}\nselect-custom-layout: {mod: mod4, key: j}\n").unwrap();
    let bindings = config.bindings().unwrap();
    assert_eq!(bindings.mod1, ["control", "shift"]);
    assert_eq!(bindings.mod2, ["option", "shift", "control"]);
    assert_eq!(bindings.mod3.as_ref().unwrap(), &["command", "future-mod"]);
    assert!(bindings.mod4.is_none());
    assert_eq!(
        bindings.commands.get("cycle-layout"),
        Some(&CommandBinding::Disabled)
    );
    let CommandBinding::Key(binding) = &bindings.commands["shrink-main"] else {
        panic!()
    };
    assert_eq!(binding.modifier, "mod3");
    assert_eq!(
        bindings.extra["shrink-main"]["future"],
        RawValue::Sequence(vec![RawValue::Bool(true), RawValue::Integer(2)])
    );
    assert!(bindings.commands.contains_key("expand-main"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    assert_eq!(load_config(&path).unwrap().0, config);
}

#[test]
fn set_bindings_rejects_new_duplicate_chords_transactionally() {
    let mut config = AppConfig::default();
    let original = config.clone();
    let mut bindings = config.bindings().unwrap();
    let focus_cw = bindings.commands["focus-cw"].clone();
    bindings.commands.insert("focus-main".into(), focus_cw);

    assert!(config.set_bindings(&bindings).is_err());
    assert_eq!(config, original);
}

#[test]
fn changing_a_modifier_definition_cannot_create_a_duplicate_chord() {
    let mut config = load("mod3: [control]\nfocus-main: {mod: mod3, key: k}\n").unwrap();
    let original = config.clone();
    let mut bindings = config.bindings().unwrap();
    bindings.mod3 = Some(vec!["option".into(), "shift".into()]);

    assert!(config.set_bindings(&bindings).is_err());
    assert_eq!(config, original);
}

#[test]
fn legacy_duplicate_chords_do_not_block_other_updates_or_disabling_one_binding() {
    let mut config =
        load("focus-cw: {mod: mod1, key: k}\nfocus-ccw: {mod: mod1, key: k}\n").unwrap();
    let mut bindings = config.bindings().unwrap();
    bindings
        .commands
        .insert("swap-cw".into(), CommandBinding::Disabled);
    config.set_bindings(&bindings).unwrap();

    bindings = config.bindings().unwrap();
    bindings
        .commands
        .insert("focus-cw".into(), CommandBinding::Disabled);
    config.set_bindings(&bindings).unwrap();

    assert!(matches!(
        config.bindings().unwrap().commands["focus-cw"],
        CommandBinding::Disabled
    ));
    assert!(matches!(
        config.bindings().unwrap().commands["focus-ccw"],
        CommandBinding::Key(_)
    ));
}

#[test]
fn preference_and_binding_updates_validate_before_mutating_or_saving() {
    let mut config = load("future: {flag: true}\n").unwrap();
    let original = config.clone();
    let mut prefs = config.preferences().unwrap();
    prefs.window_resize_step = f64::NAN;
    assert!(config.set_preferences(&prefs).is_err());
    assert_eq!(config, original);
    prefs.window_resize_step = 7.5;
    prefs.mouse_resizes_windows = true;
    config.set_preferences(&prefs).unwrap();
    assert_eq!(config.preferences().unwrap(), prefs);
    assert_eq!(config.extra["future"], original.extra["future"]);
    let mut bindings = config.bindings().unwrap();
    bindings
        .commands
        .insert("cycle-layout".into(), CommandBinding::Disabled);
    config.set_bindings(&bindings).unwrap();
    assert_eq!(config.bindings().unwrap(), bindings);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    let bytes = fs::read(&path).unwrap();
    config
        .extra
        .insert("mouse-swaps-windows".into(), RawValue::Integer(5));
    assert!(save_config(&path, &config).is_err());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn unsupported_modifiers_are_reported_without_changing_the_binding() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    fs::write(
        &path,
        "mod1: [option, future]\ncycle-layout: {mod: mod3, key: a}\n",
    )
    .unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("mod1") && d.detail == "future")
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("cycle-layout") && d.detail == "mod3")
    );
    save_config(&path, &config).unwrap();
    assert_eq!(load_config(&path).unwrap(), (config, diagnostics));
}

#[test]
fn removing_default_binding_requires_explicit_disable_without_partial_update() {
    let mut config = load("future: 7\n").unwrap();
    let original = config.clone();
    let mut bindings = config.bindings().unwrap();
    bindings.commands.remove("cycle-layout");
    assert!(config.set_bindings(&bindings).is_err());
    assert_eq!(config, original);
}

#[test]
fn a_retired_shortcut_key_reads_under_its_new_name() {
    let config = load("select-fullscreen-layout:\n  mod: mod1\n  key: x\n").unwrap();
    let bindings = config.bindings().unwrap();
    assert!(
        matches!(&bindings.commands["select-maximized-layout"], CommandBinding::Key(key) if key.key == "x")
    );
    assert!(!bindings.commands.contains_key("select-fullscreen-layout"));
    assert!(!config.extra.contains_key("select-fullscreen-layout"));
}

#[test]
fn the_new_shortcut_key_wins_over_its_retired_spelling() {
    let config = load(
        "select-fullscreen-layout:\n  mod: mod1\n  key: x\nselect-maximized-layout:\n  mod: mod1\n  key: y\n",
    )
    .unwrap();
    let bindings = config.bindings().unwrap();
    assert!(
        matches!(&bindings.commands["select-maximized-layout"], CommandBinding::Key(key) if key.key == "y")
    );
    assert!(!config.extra.contains_key("select-fullscreen-layout"));
}

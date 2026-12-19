// SPDX-License-Identifier: GPL-3.0-or-later
//! Numbered `swap-screen-N` bindings and YAML boolean words used as binding keys.

use std::collections::BTreeMap;
use std::fs;

use crate::support::load_text as load;

use tessera_config::{CommandBinding, RawValue, load_config, save_config, validate_raw_value};

/// `swap-screen-N` is a numbered configuration key, not an unknown extension:
/// a YAML chord is recognised as a command override, accepted by schema
/// validation, preserved without an unsupported-key diagnostic, and
/// round-tripped on save.
#[test]
fn numbered_swap_screen_binding_is_recognized_validated_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    fs::write(&path, "swap-screen-3: {mod: mod2, key: '3'}\n").unwrap();

    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(
        diagnostics.is_empty(),
        "swap-screen-3 is a known binding: {diagnostics:?}"
    );

    let bindings = config.bindings().unwrap();
    let Some(CommandBinding::Key(binding)) = bindings.commands.get("swap-screen-3") else {
        panic!("swap-screen-3 must be a configured key binding");
    };
    assert_eq!(binding.modifier, "mod2");
    assert_eq!(binding.key, "3");

    let raw = RawValue::Mapping(BTreeMap::from([
        ("mod".to_owned(), RawValue::String("mod2".into())),
        ("key".to_owned(), RawValue::String("3".into())),
    ]));
    validate_raw_value("swap-screen-3", &raw).expect("swap-screen-3 must pass schema validation");
    assert!(
        validate_raw_value("swap-screen-0", &raw).is_err(),
        "swap-screen-0 is outside the numbered screen range"
    );
    assert!(
        validate_raw_value("swap-screen-6", &raw).is_err(),
        "swap-screen-6 is outside the numbered screen range"
    );

    // Every numbered swap binding defaults to explicitly disabled; the YAML
    // above overrides only index 3.
    for index in 1..=5 {
        let key = format!("swap-screen-{index}");
        if key == "swap-screen-3" {
            continue;
        }
        assert_eq!(
            bindings.commands.get(&key),
            Some(&CommandBinding::Disabled),
            "`{key}` must default to disabled"
        );
    }

    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(reloaded, config);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn key_bindings_accept_yaml_boolean_literals_as_textual_keys() {
    let text = r#"
cycle-layout:
  mod: mod1
  key: n
toggle-tiling:
  mod: mod2
  key: y
toggle-float:
  mod: mod1
  key: yes
focus-main:
  mod: mod1
  key: no
focus-cw:
  mod: mod1
  key: on
focus-ccw:
  mod: mod1
  key: off
"#;
    let config = load(text).unwrap();
    let bindings = config.bindings().unwrap();

    let key_for = |cmd: &str| match bindings.commands.get(cmd) {
        Some(CommandBinding::Key(k)) => k.key.clone(),
        other => panic!("expected key binding for {cmd}, got {other:?}"),
    };

    assert_eq!(key_for("cycle-layout"), "n");
    assert_eq!(key_for("toggle-tiling"), "y");
    assert_eq!(key_for("toggle-float"), "yes");
    assert_eq!(key_for("focus-main"), "no");
    assert_eq!(key_for("focus-cw"), "on");
    assert_eq!(key_for("focus-ccw"), "off");

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(reloaded, config);
    assert!(diagnostics.is_empty());
}

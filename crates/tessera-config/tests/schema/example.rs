// SPDX-License-Identifier: GPL-3.0-or-later
//! A commented, hand-written configuration survives a save and reload.

use std::path::Path;

use tessera_config::persistence::decode_config;
use tessera_config::{AppConfig, Bindings, CONFIG_KEYS, KeyKind, ValueType, load_config};
use tessera_settings::Preferences;

const EXAMPLE: &str = include_str!("../../examples/tessera.yml");

/// A small annotated configuration in the shape a user writes by hand.
const ANNOTATED: &str = "\
# Layouts cycled by the layout shortcut.
layouts:
  - tall
  - wide

# Whether tiled windows keep outer margin spacing.
window-margins: false

# Percentage step for keyboard window resize operations.
window-resize-step: 5.0
";

#[test]
fn an_annotated_configuration_survives_a_save_and_reload_keeping_unknown_keys() {
    let dir = tempfile::tempdir().expect("temp dir");
    let target = dir.path().join("tessera.yml");
    std::fs::write(&target, format!("{ANNOTATED}\nfuture-unknown-key: kept\n"))
        .expect("write the fixture");

    let (loaded, _) = load_config(&target).expect("the fixture loads");
    tessera_config::save_config(&target, &loaded).expect("the fixture saves");

    let (reloaded, _) = load_config(&target).expect("the fixture reloads");
    assert_eq!(reloaded.layouts, loaded.layouts);
    let saved = std::fs::read_to_string(&target).expect("read back");
    assert!(
        saved.contains("future-unknown-key: kept"),
        "unknown key dropped:\n{saved}"
    );
}

/// `examples/tessera.yml` calls itself the complete default configuration, so every value it
/// sets must read as the defaults the loader starts from.
#[test]
fn the_example_configuration_reads_as_the_defaults() {
    let (mut config, diagnostics) =
        decode_config(EXAMPLE, Path::new("tessera.yml")).expect("the example loads");

    assert_eq!(diagnostics, [], "the example raises no diagnostic");
    assert_eq!(config.preferences().unwrap(), Preferences::default());
    assert_eq!(config.bindings().unwrap(), Bindings::default());
    config.extra.clear();
    assert_eq!(config, AppConfig::default());
}

/// A key without a default is shown in a comment, since the example sets defaults alone.
#[test]
fn the_example_configuration_shows_every_user_setting() {
    let shown = |key: &str, commented: bool| {
        EXAMPLE.lines().any(|line| {
            let line = if commented {
                line.trim_start_matches("# ")
            } else {
                line
            };
            line.split_once(':').is_some_and(|(name, _)| name == key)
        })
    };
    let missing: Vec<&str> = CONFIG_KEYS
        .iter()
        .filter(|entry| matches!(entry.kind, KeyKind::Setting | KeyKind::Preference))
        .filter(|entry| !shown(entry.key, entry.default.is_none()))
        .map(|entry| entry.key)
        .collect();
    assert_eq!(missing, [""; 0]);
}

/// A comment lists the options of the key below it as `Supported options: a, b.`
#[test]
fn the_example_configuration_offers_the_options_the_schema_accepts() {
    const OPTIONS: &str = "# Supported options: ";
    let mut checked = 0;
    let mut lines = EXAMPLE.lines();
    while let Some(line) = lines.next() {
        let Some(listed) = line.strip_prefix(OPTIONS) else {
            continue;
        };
        let (listed, _) = listed
            .split_once('.')
            .unwrap_or_else(|| panic!("a full stop ends the options: {line}"));
        let mut offered: Vec<&str> = listed.split(", ").collect();

        let setting = lines
            .find(|line| !line.starts_with('#'))
            .unwrap_or_default();
        let (key, _) = setting
            .split_once(':')
            .unwrap_or_else(|| panic!("a key follows its options: {line}"));
        let entry = CONFIG_KEYS.iter().find(|entry| entry.key == key);
        let Some(ValueType::Enum(variants)) = entry.map(|entry| entry.value) else {
            panic!("{key} is a choice of the registry");
        };
        let mut accepted = variants.to_vec();
        offered.sort_unstable();
        accepted.sort_unstable();
        assert_eq!(offered, accepted, "{key}");
        checked += 1;
    }
    assert!(checked > 0, "no comment starts with {OPTIONS:?}");
}

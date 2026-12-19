// SPDX-License-Identifier: GPL-3.0-or-later
//! A commented, hand-written configuration survives a save and reload.

use std::path::Path;

use tessera_config::persistence::decode_config;
use tessera_config::{AppConfig, Bindings, load_config};
use tessera_settings::Preferences;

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
    let text = include_str!("../../examples/tessera.yml");
    let (mut config, diagnostics) =
        decode_config(text, Path::new("tessera.yml")).expect("the example loads");

    assert_eq!(diagnostics, [], "the example raises no diagnostic");
    assert_eq!(config.preferences().unwrap(), Preferences::default());
    assert_eq!(config.bindings().unwrap(), Bindings::default());
    config.extra.clear();
    assert_eq!(config, AppConfig::default());
}

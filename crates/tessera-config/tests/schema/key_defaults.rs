// SPDX-License-Identifier: GPL-3.0-or-later
//! The defaults live twice: as YAML text in `CONFIG_KEYS` (the schema and the
//! configuration reference read it) and in the `Default` impls the loader
//! starts from. A document that spells every `CONFIG_KEYS` default must read
//! exactly as those impls, so the two can never drift apart.

use std::path::Path;

use tessera_config::persistence::decode_config;
use tessera_config::{AppConfig, Bindings, CONFIG_KEYS};
use tessera_settings::Preferences;

fn defaults_document() -> String {
    CONFIG_KEYS
        .iter()
        .filter_map(|entry| Some(format!("{}: {}\n", entry.key, entry.default?)))
        .collect()
}

#[test]
fn the_config_key_defaults_read_as_the_default_impls() {
    let (mut config, diagnostics) =
        decode_config(&defaults_document(), Path::new("defaults.yml")).expect("defaults load");

    assert_eq!(diagnostics, [], "the defaults raise no diagnostic");
    assert_eq!(config.preferences().unwrap(), Preferences::default());
    assert_eq!(config.bindings().unwrap(), Bindings::default());
    config.extra.clear();
    assert_eq!(config, AppConfig::default());
}

#[test]
fn every_default_binding_has_its_default_in_config_keys() {
    for command in Bindings::default().commands.keys() {
        let entry = CONFIG_KEYS
            .iter()
            .find(|entry| entry.key == command)
            .unwrap_or_else(|| panic!("{command} has no CONFIG_KEYS entry"));
        assert!(entry.default.is_some(), "{command} has no default text");
    }
}

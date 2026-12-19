// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral `tessera-settings` values and the stored configuration agree.

use tessera_config::{AppConfig, CONFIG_KEYS, RawValue, ValueType};
use tessera_settings::{RemovedFloatingRule, Settings, StoredValue, UndecodableSection};

#[test]
fn the_default_configuration_reads_as_the_default_settings() {
    assert_eq!(Settings::from(&AppConfig::default()), Settings::default());
}

#[test]
fn every_numeric_bound_of_the_key_table_is_the_one_settings_declares() {
    for entry in CONFIG_KEYS {
        match entry.value {
            ValueType::UnsignedInt { min, max } => assert_eq!(
                tessera_settings::unsigned_bounds(entry.key),
                Some((
                    min.map_or(0, |min| u32::try_from(min).unwrap_or(u32::MAX)),
                    max.map_or(u32::MAX, |max| u32::try_from(max).unwrap_or(u32::MAX)),
                )),
                "{}",
                entry.key
            ),
            ValueType::Float { min, max } => assert_eq!(
                tessera_settings::float_bounds(entry.key),
                Some((
                    min.unwrap_or(f64::NEG_INFINITY),
                    max.unwrap_or(f64::INFINITY),
                )),
                "{}",
                entry.key
            ),
            _ => {
                assert_eq!(tessera_settings::unsigned_bounds(entry.key), None);
                assert_eq!(tessera_settings::float_bounds(entry.key), None);
            }
        }
    }
}

#[test]
fn every_bounded_key_settings_declares_is_a_key_of_the_table_of_that_type() {
    for key in tessera_settings::UNSIGNED_KEYS {
        let entry = tessera_config::config_key(key).expect(key);
        assert!(
            matches!(entry.value, ValueType::UnsignedInt { .. }),
            "{key}"
        );
    }
    let step = tessera_config::config_key(tessera_settings::WINDOW_RESIZE_STEP_KEY)
        .expect("the resize step is a key of the table");
    assert!(matches!(step.value, ValueType::Float { .. }));
}

#[test]
fn an_undecodable_section_keeps_defaults_and_is_named() {
    let mut config = AppConfig::default();
    config
        .extra
        .insert("hud-duration-ms".into(), RawValue::String("soon".into()));
    let settings = Settings::from(&config);
    assert_eq!(settings.preferences, Default::default());
    assert_eq!(settings.undecodable, [UndecodableSection::Preferences]);
}

#[test]
fn a_removed_rule_is_the_neutral_type_and_restores_the_document() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "floating:\n  - id: org.example\n    window-titles: [a]\n    neg: -3\n    big: 18446744073709551615\n    ratio: 0.5\n",
    )
    .unwrap();
    let (mut config, _) = tessera_config::load_config(&path).unwrap();
    let before = config.clone();

    let removed: RemovedFloatingRule = config.remove_floating_rule(0).unwrap();
    assert_eq!(removed.bundle.bundle_id, "org.example");
    assert_eq!(removed.index, 0);
    let Some(StoredValue::Mapping(template)) = &removed.template else {
        panic!("the template stays a mapping: {:?}", removed.template);
    };
    assert_eq!(template["neg"], StoredValue::Integer(-3));
    assert_eq!(template["big"], StoredValue::Unsigned(u64::MAX));
    assert_eq!(template["ratio"], StoredValue::Float(0.5));

    config.restore_floating_rule(removed);
    assert_eq!(config, before);
}

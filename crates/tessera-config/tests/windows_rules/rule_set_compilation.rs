// SPDX-License-Identifier: GPL-3.0-or-later
//! The compiled window rules follow the configuration: the same
//! configuration compiles to the same rules, and a changed configuration
//! compiles to different rules.
//!
//! Whether the compiled copy is memoized is an internal of `tessera-core`;
//! the rules the configuration yields are the behaviour.

use tessera_config::AppConfig;
use tessera_core::model::{ApplicationIdentity, WindowRole};
use tessera_core::rules::WindowRuleSet;
use tessera_settings::FloatingBundle;

/// A configuration with one floating application.
fn config_with_floating(bundle_id: &str) -> AppConfig {
    let mut config = AppConfig::default();
    config.floating.push(FloatingBundle {
        bundle_id: bundle_id.to_string(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    });
    config
}

/// Whether the rules float the application.
fn floats(rules: &WindowRuleSet, wm_class: &str) -> bool {
    rules
        .should_float_identity(
            &ApplicationIdentity::from_wm_class(wm_class),
            WindowRole::Normal,
            None,
        )
        .floats()
}

#[test]
fn the_same_configuration_compiles_to_the_same_rules() {
    let config = config_with_floating("org.example.App");

    let first = config.rule_set().normalize();
    let second = config.rule_set().normalize();

    assert_eq!(
        first, second,
        "the same configuration must compile to the same rules"
    );
    assert!(
        floats(&first, "org.example.App"),
        "the compiled rules must float the configured application"
    );
}

#[test]
fn a_changed_configuration_compiles_to_different_rules() {
    let mut config = config_with_floating("org.example.App");
    let before = config.rule_set().normalize();

    config.floating.push(FloatingBundle {
        bundle_id: "org.example.Other".to_string(),
        window_titles: Vec::new(),
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    });
    let after = config.rule_set().normalize();

    assert_ne!(
        before, after,
        "a changed configuration must compile to different rules"
    );
    assert!(
        floats(&after, "org.example.Other"),
        "the new rule must apply"
    );
    assert!(
        floats(&after, "org.example.App"),
        "the rule that did not change must still apply"
    );
}

#[test]
fn open_fullscreen_flows_from_yaml_to_rule_and_back() {
    use std::collections::BTreeMap;
    use std::fs;
    use tessera_config::{RawValue, load_config, save_config};

    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.yml");
    let target = dir.path().join("target.yml");
    fs::write(
        &source,
        "layouts:\n  - tall\nfloating-is-blacklist: false\nfloating:\n  - id: Gimp\n    open-fullscreen: true\n",
    )
    .unwrap();
    let (config, diagnostics) = load_config(&source).unwrap();
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    assert!(
        config.floating[0].open_fullscreen,
        "the bundle must carry the flag"
    );
    let rule = config
        .rule_set()
        .floating_rules
        .iter()
        .find(|rule| rule.id == "Gimp")
        .expect("the rule must compile")
        .clone();
    assert!(
        rule.open_fullscreen,
        "the compiled rule must carry the flag"
    );
    save_config(&target, &config).unwrap();
    let raw: BTreeMap<String, RawValue> =
        serde_saphyr::from_str(&fs::read_to_string(&target).unwrap()).unwrap();
    let RawValue::Sequence(entries) = &raw["floating"] else {
        panic!("floating must save as a sequence")
    };
    let RawValue::Mapping(saved) = &entries[0] else {
        panic!("the rule must save as a mapping")
    };
    assert_eq!(
        saved.get("open-fullscreen"),
        Some(&RawValue::Bool(true)),
        "the flag must round-trip through the file"
    );
    let (again, _) = load_config(&target).unwrap();
    assert!(
        again.floating[0].open_fullscreen,
        "the reloaded bundle must keep the flag"
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs;

use tessera_config::load_config;
use tessera_core::model::{ApplicationIdentity, WindowRole};
use tessera_core::rules::{FloatReason, WindowRuleSet};

fn configured_rules(yaml: &str) -> WindowRuleSet {
    let dir = tempfile::tempdir().expect("create temp dir");
    let path = dir.path().join("config.yaml");
    fs::write(&path, yaml).expect("write test config");
    let (config, diagnostics) = load_config(&path).expect("load test config");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    config.rule_set()
}

#[test]
fn structured_identity_fields_reach_floating_rule_evaluator() {
    let rules = configured_rules(
        "layouts: [column]\nfloating:\n  - identity:\n      wm_class: 'term*'\n      bundle_id: 'org.example.Terminal'\n      process_name: 'terminal-server'\n      app_user_model_id: 'Example.Terminal'\n    role: normal\n",
    );

    for identity in [
        ApplicationIdentity::new().with_wm_class("terminal"),
        ApplicationIdentity::new().with_bundle_id("org.example.Terminal"),
        ApplicationIdentity::new().with_process_name("terminal-server"),
        ApplicationIdentity::new().with_app_user_model_id("Example.Terminal"),
    ] {
        assert_eq!(
            rules.should_float_identity(&identity, WindowRole::Normal, None),
            FloatReason::ConfiguredFloating,
            "identity {identity:?}; rules {rules:?}"
        );
    }
    assert_eq!(
        rules.should_float_identity(
            &ApplicationIdentity::new().with_process_name("unrelated"),
            WindowRole::Normal,
            None,
        ),
        FloatReason::NotFloating
    );
}

#[test]
fn structured_wm_class_rule_matches_instance_identity() {
    let rules = configured_rules(
        "layouts: [column]\nfloating:\n  - identity:\n      wm_class: 'terminal-instance'\n    role: normal\n",
    );
    let instance_identity = ApplicationIdentity::from_wm_class("terminal-instance");
    assert_eq!(
        rules.should_float_identity(&instance_identity, WindowRole::Normal, None),
        FloatReason::ConfiguredFloating
    );
}

#[test]
fn structured_role_and_legacy_identifier_title_rules_remain_supported() {
    let structured = configured_rules(
        "layouts: [column]\nfloating:\n  - identity:\n      wm_class: 'editor'\n    role: dialog\n",
    );
    let identity = ApplicationIdentity::new().with_wm_class("editor");
    assert!(structured.matches_identity(&identity, WindowRole::Dialog, None));
    assert!(!structured.matches_identity(&identity, WindowRole::Normal, None));

    let legacy = configured_rules(
        "layouts: [column]\nfloating:\n  - id: legacy-app\n    window-titles: ['Preferences']\n",
    );
    let legacy_identity = ApplicationIdentity::new().with_wm_class("legacy-app");
    assert!(!legacy.matches_identity(&legacy_identity, WindowRole::Normal, Some("Main")));
    assert!(legacy.matches_identity(&legacy_identity, WindowRole::Normal, Some("Preferences")));
}

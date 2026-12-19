// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs;

use crate::support::TempConfig;

use tessera_config::{load_config, save_config};
use tessera_core::model::{ApplicationIdentity, IdentityField, RuleSelector, WindowRole};

#[test]
fn decodes_structured_identity_and_role_into_core_window_rules() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - id: legacy-class\n    window-titles: [Dialog.*]\n  - identity:\n      wm_class: org.example.*\n      bundle_id: com.example.*\n    role: dialog\n",
    )
    .unwrap();

    let (config, _) = load_config(&file.path).expect("valid config");
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 3);
    let legacy = rules
        .iter()
        .find(|rule| rule.id == "legacy-class")
        .expect("the legacy rule");
    assert_eq!(legacy.selector, None);
    assert_eq!(legacy.window_titles, ["Dialog.*"]);
    let by_selector = |field, value| {
        rules
            .iter()
            .find(|rule| rule.selector == Some(RuleSelector::new(field, value)))
            .expect("a rule with this selector")
    };
    let wm_class = by_selector(IdentityField::WmClass, "org.example.*");
    assert_eq!(wm_class.role, Some(WindowRole::Dialog));
    by_selector(IdentityField::BundleId, "com.example.*");

    let identity = ApplicationIdentity::default().with_wm_class("org.example.App");
    assert!(wm_class.matches(&identity, WindowRole::Dialog, None));
    assert!(!wm_class.matches(&identity, WindowRole::Normal, None));
}

#[test]
fn structured_fields_round_trip_and_unknown_fields_survive() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating:\n  - identity:\n      process_name: editor\n    role: splash\n    future-field: {keep: [true, 3]}\n",
    )
    .unwrap();

    let (config, _) = load_config(&file.path).expect("valid config");
    let rules = config.rule_set().floating_rules;
    assert_eq!(
        rules[0].selector,
        Some(RuleSelector::new(IdentityField::ProcessName, "editor"))
    );
    assert_eq!(rules[0].role, Some(WindowRole::Splash));
    save_config(&file.path, &config).expect("save config");

    let saved = fs::read_to_string(&file.path).expect("read saved config");
    assert!(saved.contains("future-field: {keep: [true, 3]}"), "{saved}");
    assert!(saved.contains("process_name: editor"));
    let (reloaded, _) = load_config(&file.path).expect("reload config");
    assert_eq!(
        reloaded.rule_set().floating_rules[0].selector,
        Some(RuleSelector::new(IdentityField::ProcessName, "editor"))
    );
    assert_eq!(
        reloaded.rule_set().floating_rules[0].role,
        Some(WindowRole::Splash)
    );
}

#[test]
fn identity_type_round_trip_supports_all_fields() {
    let identity = ApplicationIdentity {
        wm_class: Some("class".into()),
        bundle_id: Some("bundle".into()),
        process_name: Some("process".into()),
        app_user_model_id: Some("aumid".into()),
        app_id: Some("org.example.App".into()),
        reported_class: None,
    };
    let text = serde_saphyr::to_string(&identity).expect("serialize identity");
    let decoded: ApplicationIdentity = serde_saphyr::from_str(&text).expect("deserialize identity");
    assert_eq!(decoded, identity);
}

#[test]
fn floating_schema_describes_identity_and_role() {
    let schema: serde_json::Value =
        serde_json::from_str(&tessera_config::json_schema()).expect("valid JSON schema");
    let variants = schema["properties"]["floating"]["items"]["oneOf"]
        .as_array()
        .expect("oneOf variants");
    let item = variants
        .iter()
        .find(|v| v["properties"]["identity"].is_object())
        .expect("variant with identity property");
    let has_required = |name: &str| {
        item["anyOf"].as_array().is_some_and(|alts| {
            alts.iter().any(|a| {
                a["required"]
                    .as_array()
                    .is_some_and(|r| r.iter().any(|k| k == name))
            })
        })
    };

    assert_eq!(
        item["properties"]["identity"]["properties"]["wm_class"]["type"],
        "string"
    );
    let roles = item["properties"]["role"]["enum"]
        .as_array()
        .expect("role enum");
    assert!(roles.iter().any(|r| r == "normal"));
    assert!(roles.iter().any(|r| r == "splash"));
    assert!(has_required("id"));
    assert!(has_required("identity"));
}

#[test]
fn backend_native_identity_fields_decode_into_core_window_rules() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - app_id: org.example.Wayland\n  - bundle_id: com.example.macOS\n  - process_name: example.exe\n",
    )
    .unwrap();

    let (config, diagnostics) = load_config(&file.path).expect("valid config");
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 3);
    assert_eq!(
        rules[0].selector,
        Some(RuleSelector::new(
            IdentityField::AppId,
            "org.example.Wayland"
        ))
    );
    assert_eq!(
        rules[1].selector,
        Some(RuleSelector::new(
            IdentityField::BundleId,
            "com.example.macOS"
        ))
    );
    assert_eq!(
        rules[2].selector,
        Some(RuleSelector::new(IdentityField::ProcessName, "example.exe"))
    );
    assert_eq!(rules[0].role, None);

    let wayland = ApplicationIdentity::default().with_app_id("org.example.Wayland");
    assert!(rules[0].matches(&wayland, WindowRole::Normal, None));
    let other = ApplicationIdentity::default().with_app_id("org.example.Other");
    assert!(!rules[0].matches(&other, WindowRole::Normal, None));

    let macos = ApplicationIdentity::default().with_bundle_id("com.example.macOS");
    assert!(rules[1].matches(&macos, WindowRole::Normal, None));
    let windows = ApplicationIdentity::default().with_process_name("example.exe");
    assert!(rules[2].matches(&windows, WindowRole::Normal, None));

    // The bundle identifier falls back to the native identity pattern.
    assert_eq!(config.floating.len(), 3);
    assert_eq!(config.floating[0].bundle_id, "org.example.Wayland");
    assert!(config.floating[0].window_titles.is_empty());
}

#[test]
fn role_stays_optional_next_to_a_native_identity() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - app_id: org.example.Wayland\n    role: dialog\n",
    )
    .unwrap();

    let (config, diagnostics) = load_config(&file.path).expect("valid config");
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].role, Some(WindowRole::Dialog));
    let identity = ApplicationIdentity::default().with_app_id("org.example.Wayland");
    assert!(rules[0].matches(&identity, WindowRole::Dialog, None));
    assert!(!rules[0].matches(&identity, WindowRole::Normal, None));
}

#[test]
fn legacy_rules_without_a_native_identity_keep_working() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - id: legacy-class\n    window-titles: [Dialog]\n  - legacy-plain\n",
    )
    .unwrap();

    let (config, diagnostics) = load_config(&file.path).expect("valid config");
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].id, "legacy-class");
    assert_eq!(rules[0].selector, None);
    assert_eq!(rules[0].window_titles, ["Dialog"]);
    assert_eq!(rules[1].id, "legacy-plain");
    assert_eq!(rules[1].selector, None);
    assert_eq!(config.floating.len(), 2);
    assert_eq!(config.floating[0].bundle_id, "legacy-class");
    assert_eq!(config.floating[1].bundle_id, "legacy-plain");
}

#[test]
fn native_identity_round_trips_and_keeps_the_legacy_shape() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - app_id: org.example.Wayland\n  - id: legacy-class\n    window-titles: [Dialog]\n",
    )
    .unwrap();

    let (config, _) = load_config(&file.path).expect("valid config");
    save_config(&file.path, &config).expect("save config");

    let saved = fs::read_to_string(&file.path).expect("read saved config");
    assert!(saved.contains("app_id: org.example.Wayland"), "{saved}");
    assert!(saved.contains("id: legacy-class"), "{saved}");

    let (reloaded, _) = load_config(&file.path).expect("reload config");
    let rules = reloaded.rule_set().floating_rules;
    assert_eq!(
        rules[0].selector,
        Some(RuleSelector::new(
            IdentityField::AppId,
            "org.example.Wayland"
        ))
    );
    assert_eq!(rules[1].id, "legacy-class");
    assert_eq!(rules[1].selector, None);
}

#[test]
fn legacy_id_string_and_mapping_forms_stay_backward_compatible() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - com.apple.Safari\n  - id: org.mozilla.firefox\n    window-titles: [Dialog]\n",
    )
    .unwrap();

    let (config, diagnostics) = load_config(&file.path).expect("valid config");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 2);
    assert_eq!(rules[0].id, "com.apple.Safari");
    assert_eq!(rules[0].selector, None);
    assert_eq!(rules[0].window_titles, Vec::<String>::new());
    assert_eq!(rules[1].id, "org.mozilla.firefox");
    assert_eq!(rules[1].selector, None);
    assert_eq!(rules[1].window_titles, ["Dialog"]);
}

#[test]
fn legacy_floating_yaml_round_trips_unchanged() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - com.apple.Safari\n  - id: org.mozilla.firefox\n    window-titles: [Dialog]\n",
    )
    .unwrap();

    let (config, _) = load_config(&file.path).expect("valid config");
    save_config(&file.path, &config).expect("save config");
    let saved = fs::read_to_string(&file.path).expect("read saved config");
    assert!(saved.contains("com.apple.Safari"));
    assert!(saved.contains("org.mozilla.firefox"));
    let (reloaded, _) = load_config(&file.path).expect("reload config");
    assert_eq!(
        reloaded.rule_set().floating_rules,
        config.rule_set().floating_rules
    );
    assert_eq!(reloaded.floating, config.floating);
}

#[test]
fn rich_identity_supports_wm_instance_and_inner_role() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - identity:\n      wm_class: org.example.Editor\n      wm_instance: org.example-editor\n      role: dialog\n",
    )
    .unwrap();

    let (config, _) = load_config(&file.path).expect("valid config");
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 2);
    assert_eq!(
        rules[0].selector,
        Some(RuleSelector::new(
            IdentityField::WmClass,
            "org.example.Editor"
        ))
    );
    assert_eq!(rules[0].role, Some(WindowRole::Dialog));
    // `wm_instance` has no core selector field: it stays the legacy glob over
    // the WM_CLASS instance (core matches it against the instance or the class).
    assert_eq!(rules[1].id, "org.example-editor");
    assert_eq!(rules[1].selector, None);
    assert_eq!(rules[1].role, Some(WindowRole::Dialog));
}

#[test]
fn id_key_accepts_rich_identity_and_unknown_keys_survive() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - id:\n      wm_class: org.example.*\n      role: dialog\n    future-field: keep\n",
    )
    .unwrap();

    let (config, _) = load_config(&file.path).expect("valid config");
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 1);
    assert_eq!(
        rules[0].selector,
        Some(RuleSelector::new(IdentityField::WmClass, "org.example.*"))
    );
    assert_eq!(rules[0].role, Some(WindowRole::Dialog));

    save_config(&file.path, &config).expect("save config");
    let saved = fs::read_to_string(&file.path).expect("read saved config");
    assert!(saved.contains("future-field"));
    assert!(saved.contains("org.example.*"));
    let (reloaded, _) = load_config(&file.path).expect("reload config");
    assert_eq!(reloaded.rule_set().floating_rules, rules);
}

#[test]
fn an_unrecognized_identity_key_names_the_key_and_the_accepted_ones() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - id:\n      wm_clas: x\n",
    )
    .unwrap();

    let error = match load_config(&file.path) {
        Err(error) => error,
        Ok(_) => panic!("a typo'd identity key must fail the load"),
    };
    let message = error.to_string();
    assert!(message.contains("id.wm_clas"), "{message}");
    assert!(message.contains("wm_class"), "{message}");
}

#[test]
fn an_unknown_identity_key_survives_with_a_diagnostic() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - id:\n      wm_class: org.example.*\n      wm_clas: typo\n      role: dialog\n",
    )
    .unwrap();

    let (config, diagnostics) = load_config(&file.path).expect("valid config");
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 1);
    assert_eq!(
        rules[0].selector,
        Some(RuleSelector::new(IdentityField::WmClass, "org.example.*"))
    );
    assert_eq!(rules[0].role, Some(WindowRole::Dialog));
    // Exactly one diagnostic: `role` is a known identity key, `wm_clas` is not.
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.code, "error-config-unsupported-key");
    assert_eq!(diagnostic.field.as_deref(), Some("floating[0].id.wm_clas"));

    save_config(&file.path, &config).expect("save config");
    let saved = fs::read_to_string(&file.path).expect("read saved config");
    assert!(
        saved.lines().any(|l| l.trim() == "wm_clas: typo"),
        "{saved}"
    );
    let (_, reloaded_diagnostics) = load_config(&file.path).expect("reload config");
    assert_eq!(
        reloaded_diagnostics[0].field.as_deref(),
        Some("floating[0].id.wm_clas")
    );
}

#[test]
fn the_id_slot_wins_field_by_field_over_identity() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating-is-blacklist: false\nfloating:\n  - id:\n      wm_class: org.example.Main\n    identity:\n      wm_class: org.example.Other\n      bundle_id: com.example.Bundle\n",
    )
    .unwrap();

    let (config, _) = load_config(&file.path).expect("valid config");
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules.len(), 2);
    assert_eq!(
        rules[0].selector,
        Some(RuleSelector::new(
            IdentityField::WmClass,
            "org.example.Main"
        ))
    );
    assert_eq!(
        rules[1].selector,
        Some(RuleSelector::new(
            IdentityField::BundleId,
            "com.example.Bundle"
        ))
    );
}

#[test]
fn the_raw_template_and_the_typed_rule_pick_the_same_pattern_for_every_native_field() {
    for field in ["app_id", "bundle_id", "process_name"] {
        let file = TempConfig::with("");
        fs::write(
            &file.path,
            format!(
                "floating:\n  - {field}: native.value\n    identity:\n      wm_instance: instance.value\n"
            ),
        )
        .unwrap();

        let (config, _) = load_config(&file.path).expect("valid config");
        let rules = config.rule_set().floating_rules;
        assert_eq!(config.floating[0].bundle_id, "native.value", "{field}");
        assert_eq!(rules[0].selector.as_ref().unwrap().pattern, "native.value");
    }
}

#[test]
fn the_id_slot_beats_the_identity_slot_for_the_bundle_id() {
    let file = TempConfig::with("");
    fs::write(
        &file.path,
        "floating:\n  - id:\n      app_id: from.id\n    identity:\n      app_id: from.identity\n      wm_class: from.class\n",
    )
    .unwrap();

    let (config, _) = load_config(&file.path).expect("valid config");
    assert_eq!(config.floating[0].bundle_id, "from.class");
    let rules = config.rule_set().floating_rules;
    assert_eq!(rules[0].selector.as_ref().unwrap().pattern, "from.class");
}

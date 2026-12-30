// SPDX-License-Identifier: GPL-3.0-or-later
//! Value validation: negative margins and padding, ratio bounds and unknown layout names are rejected.

use std::collections::BTreeMap;
use std::path::Path;

use tessera_config::persistence::decode_config;
use tessera_config::{ConfigError, RawValue, validate_raw_value};
use tessera_core::layout::LayoutId;
#[test]
fn single_read_preserves_binding_spelling_and_diagnostic_line() {
    let path = Path::new("config.yml");
    let yaml = "toggle-float: {mod: mod1, key: yes}\nwindow-margins: off\ncustom-value: kept\nfloating:\n  - id: org.example.App\n    window-titles: [Dialog]\n";
    let (config, _) = decode_config(yaml, path).unwrap();
    let bindings = config.bindings().unwrap();
    let tessera_config::CommandBinding::Key(binding) = &bindings.commands["toggle-float"] else {
        panic!("expected a key binding");
    };
    assert_eq!(binding.key, "yes");
    assert!(!config.window_margins);
    assert_eq!(
        config.extra.get("custom-value"),
        Some(&RawValue::String("kept".into()))
    );
    assert_eq!(config.floating[0].bundle_id, "org.example.App");

    assert!(decode_config("window-margin-size: null\n", path).is_err());
    assert!(decode_config("", path).is_ok());
    assert!(matches!(
        decode_config("window-margins: true\nwindow-margin-size: invalid\n", path),
        Err(ConfigError::Parse { line: Some(2), .. })
    ));
}

#[test]
fn validation_rejects_negative_margins_and_padding() {
    let negative_margin_keys = [
        "window-margin-size",
        "screen-padding-top",
        "screen-padding-right",
        "screen-padding-bottom",
        "screen-padding-left",
    ];

    for key in negative_margin_keys {
        let raw_negative = RawValue::Integer(-1);
        let result = validate_raw_value(key, &raw_negative);
        assert!(
            result.is_err(),
            "Expected negative value for {key} to be rejected by schema validation, got: {result:?}"
        );

        let yaml = format!("{key}: -5\n");
        let decoded = decode_config(&yaml, Path::new("config.yml"));
        assert!(
            matches!(decoded, Err(ConfigError::Parse { .. })),
            "Expected negative value in YAML for {key} to fail parsing, got: {decoded:?}"
        );
    }

    // Zero and positive values are valid non-negative numbers
    assert!(validate_raw_value("window-margin-size", &RawValue::Integer(0)).is_ok());
    assert!(validate_raw_value("window-margin-size", &RawValue::Integer(12)).is_ok());
    assert!(validate_raw_value("screen-padding-top", &RawValue::Integer(0)).is_ok());
    assert!(validate_raw_value("screen-padding-top", &RawValue::Integer(24)).is_ok());
}

#[test]
fn validation_rejects_invalid_ratio_bounds() {
    // 1. Workspace layout mapping validation rejects split ratios <= 0.0 or >= 1.0
    let invalid_ratios = [-0.5, 0.0, 1.0, 1.5, f64::NAN, f64::INFINITY];
    for ratio in invalid_ratios {
        let mut entry = BTreeMap::new();
        entry.insert("layout".to_string(), RawValue::String("tall".to_string()));
        entry.insert("main-pane-ratio".to_string(), RawValue::Float(ratio));

        let mut entries = BTreeMap::new();
        entries.insert("1".to_string(), RawValue::Mapping(entry));

        let raw_mapping = RawValue::Mapping(entries);
        let result = validate_raw_value("tessera-workspace-layouts", &raw_mapping);
        assert!(
            result.is_err(),
            "Expected ratio {ratio} to be rejected for tessera-workspace-layouts, got: {result:?}"
        );
    }

    // Valid ratio in accepted bounds succeeds
    let mut valid_entry = BTreeMap::new();
    valid_entry.insert("layout".to_string(), RawValue::String("tall".to_string()));
    valid_entry.insert("main-pane-ratio".to_string(), RawValue::Float(0.5));
    let mut valid_entries = BTreeMap::new();
    valid_entries.insert("1".to_string(), RawValue::Mapping(valid_entry));
    assert!(
        validate_raw_value(
            "tessera-workspace-layouts",
            &RawValue::Mapping(valid_entries)
        )
        .is_ok()
    );
}
#[test]
fn unknown_layout_names_are_diagnosed_and_rejected() {
    // Deserialization flags unknown layout in `layouts` with a diagnostic and preserves it in `unknown_layouts`
    let yaml = "layouts:\n  - tall\n  - unsupported-layout-alpha\n  - wide\n";
    let (config, diagnostics) = decode_config(yaml, Path::new("config.yml"))
        .expect("Config with unknown layout must decode");

    assert_eq!(config.layouts, vec![LayoutId::Tall, LayoutId::Wide]);
    assert_eq!(
        config.unknown_layouts,
        vec!["unsupported-layout-alpha".to_string()]
    );
    let unknown_diag = diagnostics
        .iter()
        .find(|d| d.code == "error-config-unknown-layout");
    assert!(
        unknown_diag.is_some(),
        "Expected error-config-unknown-layout diagnostic"
    );
    let diag = unknown_diag.unwrap();
    assert_eq!(diag.field.as_deref(), Some("layouts"));
    assert_eq!(diag.detail, "unsupported-layout-alpha");

    // Unsupported layout name in workspace layouts mapping is rejected
    let mut entry = BTreeMap::new();
    entry.insert(
        "layout".to_string(),
        RawValue::String("unsupported-layout-alpha".to_string()),
    );
    let mut entries = BTreeMap::new();
    entries.insert("1".to_string(), RawValue::Mapping(entry));
    let raw_mapping = RawValue::Mapping(entries);
    let result = validate_raw_value("tessera-workspace-layouts", &raw_mapping);
    assert!(
        result.is_err(),
        "Expected workspace layout with unsupported layout name to be rejected, got: {result:?}"
    );
}

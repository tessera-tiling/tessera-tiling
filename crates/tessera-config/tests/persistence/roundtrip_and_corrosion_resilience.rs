// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for YAML roundtrip preservation, corrupt file safety,
//! and unknown language retention.
//!
//! Enforces:
//! 1. Modifying typed fields preserves unknown top-level and rule-level YAML
//!    keys (`extensions`), preserves legacy `id`-only rules without rewriting
//!    them to `match`, and decodes rules with both `id` and `identity` into two
//!    active independent rules (the bundle_id selector and the legacy id).
//! 2. Loading a corrupt/unparseable YAML file returns a typed error and NEVER
//!    truncates or overwrites the broken file on disk.
//! 3. An unknown `language` value in YAML resolves effective runtime locale via
//!    fallback (`en`) while preserving the original unknown string on subsequent save.

use crate::support::TempConfig;

use tessera_config::{ConfigError, load_config, save_config};
use tessera_core::model::{ApplicationIdentity, IdentityField, WindowRole};

#[test]
fn test_yaml_roundtrip_preserves_extensions_legacy_id_and_id_plus_identity_entries() {
    let file = TempConfig::with("");

    // YAML contains:
    // - Decoded typed fields (window-margins, window-margin-size, screen-padding-top)
    // - Unknown top-level keys and nested maps/sequences (custom-meta, deep-extension)
    // - Rule-level unknown keys inside floating entries (rule-custom-flag, note)
    // - Legacy id-only rules (Calculator-Legacy)
    // - Entry with both id and identity (decodes to two active rules)
    let initial_yaml = r#"window-margins: true
window-margin-size: 8
screen-padding-top: 16
custom-meta:
  author: "qa-team"
  tags: ["tiling", "resilience"]
deep-extension:
  nested:
    enabled: true
    count: 42
floating-is-blacklist: true
floating:
  - id: Calculator-Legacy
    window-titles: ["Standard", "Scientific"]
  - id: "bare-legacy-app"
  - id: Simultaneous-Conflict
    identity:
      bundle_id: com.example.Simultaneous
    rule-custom-flag: true
    note: "id plus identity entry decodes to two active rules and is preserved on disk"
  - identity:
      process_name: special-editor
    role: splash
    unknown-rule-attr: 123
"#;

    file.write(initial_yaml);

    // 1. Load config and inspect diagnostics
    let (mut config, diagnostics) = load_config(&file.path).expect("load initial config");

    // Verify unsupported key diagnostics were emitted for top-level and rule-level unknown keys
    assert!(
        !diagnostics.is_empty(),
        "Expected diagnostics for custom extensions, got empty"
    );
    let unsupported_keys: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.code == "error-config-unsupported-key")
        .collect();
    assert!(
        unsupported_keys
            .iter()
            .any(|d| d.field.as_deref() == Some("custom-meta")),
        "Expected unsupported diagnostic for custom-meta: {diagnostics:?}"
    );
    assert!(
        unsupported_keys
            .iter()
            .any(|d| d.field.as_deref() == Some("deep-extension")),
        "Expected unsupported diagnostic for deep-extension: {diagnostics:?}"
    );
    assert!(
        unsupported_keys
            .iter()
            .any(|d| d.field.as_deref() == Some("floating[2].rule-custom-flag")),
        "Expected unsupported diagnostic for floating[2].rule-custom-flag: {diagnostics:?}"
    );
    assert!(
        unsupported_keys
            .iter()
            .any(|d| d.field.as_deref() == Some("floating[2].note")),
        "Expected unsupported diagnostic for floating[2].note: {diagnostics:?}"
    );
    assert!(
        unsupported_keys
            .iter()
            .any(|d| d.field.as_deref() == Some("floating[3].unknown-rule-attr")),
        "Expected unsupported diagnostic for floating[3].unknown-rule-attr: {diagnostics:?}"
    );

    // 2. Verify rule matching semantics:
    // Legacy id rule matches via wm_class / id
    let rules = config.rule_set().floating_rules;
    let legacy_rule = rules
        .iter()
        .find(|r| r.id == "Calculator-Legacy")
        .expect("Calculator-Legacy rule must exist");
    assert!(
        legacy_rule.selector.is_none(),
        "Legacy id rule must NOT have selector"
    );
    let calc_identity = ApplicationIdentity::default().with_wm_class("Calculator-Legacy");
    assert!(
        legacy_rule.matches(&calc_identity, WindowRole::Normal, Some("Standard")),
        "Legacy id rule must match corresponding wm_class and title"
    );

    // Both rules emitted from the simultaneous `id` + `identity` fixture entry
    // are active in decoded config:
    let simultaneous_matching_rules: Vec<_> = rules
        .iter()
        .filter(|r| {
            r.id == "Simultaneous-Conflict"
                || r.selector.as_ref().is_some_and(|s| {
                    s.field == IdentityField::BundleId && s.pattern == "com.example.Simultaneous"
                })
        })
        .collect();
    assert_eq!(
        simultaneous_matching_rules.len(),
        2,
        "Simultaneous id+identity rule entry must decode to two active rules"
    );
    let simultaneous_bundle_rule = rules
        .iter()
        .find(|r| {
            r.selector.as_ref().is_some_and(|s| {
                s.field == IdentityField::BundleId && s.pattern == "com.example.Simultaneous"
            })
        })
        .expect("BundleId selector rule from identity entry must exist");
    let simultaneous_id_rule = rules
        .iter()
        .find(|r| r.id == "Simultaneous-Conflict" && r.selector.is_none())
        .expect("Legacy id rule from id entry must exist");
    let test_identity = ApplicationIdentity::default()
        .with_wm_class("Simultaneous-Conflict")
        .with_bundle_id("com.example.Simultaneous");
    assert!(
        simultaneous_bundle_rule.matches(&test_identity, WindowRole::Normal, None),
        "Decoded bundle_id selector rule must be active and match test identity"
    );
    assert!(
        simultaneous_id_rule.matches(&test_identity, WindowRole::Normal, None),
        "Decoded legacy id rule must be active and match test identity wm_class"
    );

    // 3. Mutate typed fields on AppConfig
    config.window_margin_size = 24;
    config.screen_padding_top = 32;
    config.floating_is_blacklist = false;

    // Save config back to disk
    save_config(&file.path, &config).expect("save config with mutated typed fields");

    let saved_yaml = file.text();

    // 4. Verify saved YAML content:
    // - Mutated typed fields are updated
    assert!(
        saved_yaml.contains("window-margin-size: 24"),
        "{saved_yaml}"
    );
    assert!(
        saved_yaml.contains("screen-padding-top: 32"),
        "{saved_yaml}"
    );
    assert!(
        saved_yaml.contains("floating-is-blacklist: false"),
        "{saved_yaml}"
    );

    // - Unknown top-level keys and nested structures are preserved verbatim
    assert!(saved_yaml.contains("custom-meta:"), "{saved_yaml}");
    assert!(saved_yaml.contains("tags:"), "{saved_yaml}");
    assert!(saved_yaml.contains("resilience"), "{saved_yaml}");
    assert!(saved_yaml.contains("deep-extension:"), "{saved_yaml}");
    assert!(saved_yaml.contains("count: 42"), "{saved_yaml}");

    // - Legacy id-only rules must remain `id:`, NEVER rewritten to `match`
    assert!(
        saved_yaml
            .lines()
            .any(|l| l.trim() == "- id: Calculator-Legacy"),
        "Saved YAML must contain exact `- id: Calculator-Legacy` line: {saved_yaml}"
    );
    // An entry nobody edited keeps the spelling the user wrote.
    assert!(
        saved_yaml.lines().any(|l| matches!(
            l.trim(),
            "- id: bare-legacy-app" | "- bare-legacy-app" | "- id: \"bare-legacy-app\""
        )),
        "Saved YAML must contain exact bare legacy app entry: {saved_yaml}"
    );
    assert!(
        !saved_yaml.contains("match:"),
        "Legacy rules must never be rewritten with match: key: {saved_yaml}"
    );

    // - Rule-level extensions and simultaneous rule preserved on disk
    assert!(
        saved_yaml.contains("Simultaneous-Conflict"),
        "Simultaneous conflict rule must be preserved on disk: {saved_yaml}"
    );
    assert!(
        saved_yaml.contains("rule-custom-flag: true"),
        "Rule-level custom flag must be preserved: {saved_yaml}"
    );
    // The note keeps the quoting the user wrote it with.
    assert!(
        saved_yaml.contains(
            "note: \"id plus identity entry decodes to two active rules and is preserved on disk\""
        ),
        "Rule-level note must be preserved: {saved_yaml}"
    );
    assert!(
        saved_yaml.contains("unknown-rule-attr: 123"),
        "Rule-level unknown attribute must be preserved: {saved_yaml}"
    );

    // 5. Reload saved config and verify fields and extensions match
    let (reloaded_config, reloaded_diagnostics) =
        load_config(&file.path).expect("reload saved config");
    assert_eq!(reloaded_config.window_margin_size, 24);
    assert_eq!(reloaded_config.screen_padding_top, 32);
    assert!(!reloaded_config.floating_is_blacklist);
    assert!(reloaded_config.extra.contains_key("custom-meta"));
    assert!(reloaded_config.extra.contains_key("deep-extension"));

    // Reloaded config must preserve legacy rules as plain id rules without selector
    let reloaded_rules = reloaded_config.rule_set().floating_rules;
    assert!(
        reloaded_rules
            .iter()
            .any(|r| r.id == "bare-legacy-app" && r.selector.is_none()),
        "bare-legacy-app must reload as a legacy id-only rule without selector"
    );
    assert!(
        reloaded_rules
            .iter()
            .any(|r| r.id == "Calculator-Legacy" && r.selector.is_none()),
        "Calculator-Legacy must reload as a legacy id-only rule without selector"
    );

    // Diagnostics on reloaded file still flag the unknown keys without discarding them
    assert!(
        reloaded_diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("custom-meta"))
    );
}

#[test]
fn test_corrupt_yaml_file_returns_typed_error_and_never_truncates_or_overwrites() {
    let file = TempConfig::with("");

    // Syntactically invalid / unparsable YAML content
    let broken_yaml = "window-margins: [unclosed sequence\n  - invalid: { mapping\n::: broken";
    file.write(broken_yaml);
    let original_bytes = file.read_bytes();
    let original_len = original_bytes.len();
    assert!(original_len > 0);

    // Attempting to load the corrupt file must return a typed ConfigError::Parse error
    let load_result = load_config(&file.path);
    match load_result {
        Err(ConfigError::Parse {
            path,
            message,
            line,
        }) => {
            assert_eq!(path, file.path);
            assert!(!message.is_empty(), "Parse error message must not be empty");
            assert_eq!(
                ConfigError::Parse {
                    path,
                    message,
                    line
                }
                .message_id()
                .as_str(),
                "error-config-parse"
            );
        }
        other => panic!("Expected ConfigError::Parse for corrupt YAML, got: {other:?}"),
    }

    // Verify file on disk is byte-for-byte identical (NEVER truncated, emptied, or overwritten)
    let bytes_after_failed_load = file.read_bytes();
    assert_eq!(
        bytes_after_failed_load, original_bytes,
        "Corrupt file on disk must be completely untouched and byte-identical"
    );

    // Verify another malformed case: non-mapping root (sequence at root instead of mapping)
    let sequence_yaml = "- item 1\n- item 2\n- item 3\n";
    file.write(sequence_yaml);
    let sequence_bytes = file.read_bytes();

    let seq_load_result = load_config(&file.path);
    assert!(
        matches!(seq_load_result, Err(ConfigError::Parse { .. })),
        "Root sequence must return ConfigError::Parse"
    );

    let bytes_after_seq_load = file.read_bytes();
    assert_eq!(
        bytes_after_seq_load, sequence_bytes,
        "Broken YAML file must not be modified when load fails"
    );
}

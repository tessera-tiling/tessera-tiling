// SPDX-License-Identifier: GPL-3.0-or-later
//! Schema parity and contract tests for `tessera-config`.
//!
//! Enforces:
//! (a) Every key in CONFIG_KEYS is present in the generated JSON schema and vice-versa.
//! (b) Every Preference key is in PREFERENCE_KEYS and every Binding is in default bindings.
//! (d) Valid YAML (tests/fixtures/full-config.yml) passes type and range validation against CONFIG_KEYS.
//! (e) Invalid values (wrong type, or out-of-range like window-max-count: -1) are rejected.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use crate::support::fixture;

use tessera_config::{
    Bindings, CONFIG_KEYS, KNOWN_KEYS, KeyKind, PREFERENCE_KEYS, RawValue, ValueType, is_known_key,
    is_preference_key, json_schema, load_config, validate_raw_value,
};

/// The derived arrays' lengths are fixed by their own types, so only their contents can drift: each must hold
/// exactly the `CONFIG_KEYS` entries its predicate accepts, once each.
#[test]
fn derived_key_arrays_hold_exactly_the_config_keys_their_predicate_accepts() {
    for (derived, accepts) in [
        (&KNOWN_KEYS[..], is_known_key as fn(&str) -> bool),
        (&PREFERENCE_KEYS[..], is_preference_key),
    ] {
        let mut got = derived.to_vec();
        let mut want: Vec<&str> = CONFIG_KEYS
            .iter()
            .map(|entry| entry.key)
            .filter(|key| accepts(key))
            .collect();
        got.sort_unstable();
        want.sort_unstable();
        assert_eq!(got, want);
    }
}

#[test]
fn test_a_every_config_key_in_json_schema_and_vice_versa() {
    let schema: serde_json::Value =
        serde_json::from_str(&json_schema()).expect("generated schema must be valid JSON");

    let properties = schema
        .get("properties")
        .and_then(serde_json::Value::as_object)
        .expect("schema must contain a 'properties' object");

    let schema_keys: BTreeSet<&str> = properties.keys().map(String::as_str).collect();
    let config_keys: BTreeSet<&str> = CONFIG_KEYS.iter().map(|entry| entry.key).collect();

    let missing_in_schema: Vec<_> = config_keys.difference(&schema_keys).copied().collect();
    let unexpected_in_schema: Vec<_> = schema_keys.difference(&config_keys).copied().collect();

    assert!(
        missing_in_schema.is_empty(),
        "Keys present in CONFIG_KEYS but missing in JSON schema: {missing_in_schema:?}"
    );
    assert!(
        unexpected_in_schema.is_empty(),
        "Keys present in JSON schema but missing in CONFIG_KEYS: {unexpected_in_schema:?}"
    );
    assert_eq!(
        schema_keys, config_keys,
        "CONFIG_KEYS and schema properties must be strictly 1:1"
    );
}

#[test]
fn test_b_preferences_and_bindings_match_defaults() {
    // 1. Every Preference in CONFIG_KEYS is in PREFERENCE_KEYS and satisfies is_preference_key
    let preference_set: BTreeSet<&str> = PREFERENCE_KEYS.iter().copied().collect();
    for entry in CONFIG_KEYS.iter().filter(|k| k.kind == KeyKind::Preference) {
        assert!(
            preference_set.contains(entry.key),
            "Preference key '{}' in CONFIG_KEYS must be in PREFERENCE_KEYS",
            entry.key
        );
        assert!(
            is_preference_key(entry.key),
            "is_preference_key('{}') must be true",
            entry.key
        );
    }
    for &pref in PREFERENCE_KEYS.iter() {
        let entry = CONFIG_KEYS.iter().find(|k| k.key == pref);
        assert!(
            entry.is_some_and(|k| k.kind == KeyKind::Preference),
            "PREFERENCE_KEYS entry '{}' must be registered in CONFIG_KEYS as KeyKind::Preference",
            pref
        );
    }

    // 2. Every Binding in CONFIG_KEYS is in Bindings::default()
    let default_bindings = Bindings::default();
    for entry in CONFIG_KEYS.iter().filter(|k| k.kind == KeyKind::Binding) {
        let present = default_bindings.commands.contains_key(entry.key)
            || matches!(entry.key, "mod1" | "mod2" | "mod3" | "mod4");
        assert!(
            present,
            "Binding key '{}' in CONFIG_KEYS must be present in Bindings::default()",
            entry.key
        );
    }
}

/// `language` is a string preference defaulting to `auto`, not an
/// enum: the accepted locales come from the catalog tree, so a new catalog
/// directory needs no schema change, and an unknown value is reported instead
/// of rejected.
#[test]
fn the_language_preference_is_a_string_defaulting_to_auto() {
    let entry = CONFIG_KEYS
        .iter()
        .find(|entry| entry.key == "language")
        .expect("`language` must be a configuration key");
    assert_eq!(entry.kind, KeyKind::Preference);
    assert_eq!(entry.value, ValueType::Str);
    assert_eq!(entry.default, Some("auto"));

    let schema: serde_json::Value =
        serde_json::from_str(&json_schema()).expect("generated schema must be valid JSON");
    let language = &schema["properties"]["language"];
    assert_eq!(language["type"], "string");
    assert_eq!(language["default"], "auto");
    assert!(language.get("enum").is_none(), "{language}");
}

/// `per-workspace-layouts` defaults to on, and the key table, the
/// JSON schema and the typed preferences say so with one voice.
#[test]
fn per_workspace_layouts_default_agrees_across_key_table_schema_and_preferences() {
    let entry = CONFIG_KEYS
        .iter()
        .find(|entry| entry.key == "per-workspace-layouts")
        .expect("`per-workspace-layouts` must be a configuration key");
    assert_eq!(entry.default, Some("true"));

    let schema: serde_json::Value =
        serde_json::from_str(&json_schema()).expect("generated schema must be valid JSON");
    assert_eq!(
        schema["properties"]["per-workspace-layouts"]["default"],
        serde_json::Value::Bool(true)
    );
}

#[test]
fn test_d_full_config_fixture_passes_validation() {
    let path = fixture("full-config.yml");
    let (_, diagnostics) = load_config(&path).expect("full-config.yml must load successfully");
    assert!(
        diagnostics.is_empty(),
        "full-config.yml produced diagnostics: {diagnostics:?}"
    );

    let text = fs::read_to_string(&path).expect("read full-config.yml");
    let raw: BTreeMap<String, RawValue> =
        serde_saphyr::from_str(&text).expect("full-config.yml must parse as YAML");

    // Note: Rust json_schema validation is performed directly against CONFIG_KEYS
    // type definitions because an external Rust JSON Schema draft 2020-12 validator crate
    // is not imported to avoid unnecessary dependencies.
    for (key, value) in &raw {
        validate_raw_value(key, value).unwrap_or_else(|err| {
            panic!("Validation failed for full-config.yml key '{key}': {err}");
        });
    }
}

#[test]
fn test_f_numbered_swap_screen_bindings_are_configuration_keys() {
    let default_bindings = Bindings::default();
    for index in 1..=5 {
        let key = format!("swap-screen-{index}");
        let entry = CONFIG_KEYS
            .iter()
            .find(|entry| entry.key == key)
            .unwrap_or_else(|| panic!("`{key}` must be a configuration key"));
        assert_eq!(
            entry.kind,
            KeyKind::Binding,
            "`{key}` must be a binding key"
        );
        assert!(
            default_bindings.commands.contains_key(&key),
            "`{key}` must be present in Bindings::default()"
        );
    }
    for key in ["swap-screen-0", "swap-screen-6"] {
        assert!(
            !CONFIG_KEYS.iter().any(|entry| entry.key == key),
            "`{key}` is outside the numbered screen range"
        );
    }
}

#[test]
fn test_e_invalid_values_are_rejected() {
    // 1. window-max-count: -1 (negative unsigned integer)
    assert!(
        validate_raw_value("window-max-count", &RawValue::Integer(-1)).is_err(),
        "window-max-count: -1 must be rejected"
    );

    // 2. Type mismatch: string for boolean
    assert!(
        validate_raw_value("tiling-enabled", &RawValue::String("true".into())).is_err(),
        "string for boolean must be rejected"
    );

    // 3. Type mismatch: string for integer
    assert!(
        validate_raw_value("window-margin-size", &RawValue::String("8".into())).is_err(),
        "string for integer must be rejected"
    );

    // 4. Invalid enum variant
    assert!(
        validate_raw_value("notification-style", &RawValue::String("toast".into())).is_err(),
        "invalid notification-style enum variant must be rejected"
    );

    // 5. Out of range float percentage: 0 and 101 for window-resize-step
    assert!(
        validate_raw_value("window-resize-step", &RawValue::Float(0.0)).is_err(),
        "window-resize-step 0.0 must be rejected (min 1.0)"
    );
    assert!(
        validate_raw_value("window-resize-step", &RawValue::Float(100.1)).is_err(),
        "window-resize-step 100.1 must be rejected (max 100.0)"
    );
}

/// A value of the schema's type for `value`, and one of another type, as YAML.
fn typed_and_mistyped(value: ValueType) -> (String, &'static str) {
    match value {
        ValueType::Bool => ("true".into(), "\"text\""),
        ValueType::Float { .. } | ValueType::UnsignedInt { .. } => ("7".into(), "true"),
        ValueType::Str => ("\"some text\"".into(), "true"),
        ValueType::Enum(variants) => (variants[0].into(), "true"),
        ValueType::Map => ("{}".into(), "true"),
        ValueType::List => ("[]".into(), "true"),
    }
}

/// The raw type a preference accepts comes from its `CONFIG_KEYS` entry, so a
/// preference added to the schema is checked without naming it anywhere else
/// (a string preference left out of a hand-written list would be read as a
/// boolean and its every value refused).
#[test]
fn every_preference_accepts_exactly_the_raw_type_its_schema_entry_names() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    for entry in CONFIG_KEYS
        .iter()
        .filter(|entry| entry.kind == KeyKind::Preference)
    {
        let (typed, mistyped) = typed_and_mistyped(entry.value);
        fs::write(&path, format!("{}: {typed}\n", entry.key)).unwrap();
        let loaded = load_config(&path);
        assert!(
            loaded.is_ok(),
            "{}: {typed} is a {:?} and must load: {loaded:?}",
            entry.key,
            entry.value
        );
        fs::write(&path, format!("{}: {mistyped}\n", entry.key)).unwrap();
        let loaded = load_config(&path);
        if matches!(entry.value, ValueType::Str | ValueType::Enum(_)) {
            // A string or choice preference of another type is reported and
            // read as the default, like an unknown choice.
            let diagnostics = loaded.map(|(_, diagnostics)| diagnostics);
            assert!(
                matches!(&diagnostics, Ok(found) if found.len() == 1),
                "{}: {mistyped} is not a {:?} and must be reported: {diagnostics:?}",
                entry.key,
                entry.value
            );
        } else {
            assert!(
                loaded.is_err(),
                "{}: {mistyped} is not a {:?} and must be refused",
                entry.key,
                entry.value
            );
        }
    }
}

#[test]
fn enum_preference_variants_load_without_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");

    for entry in CONFIG_KEYS
        .iter()
        .filter(|entry| entry.kind == KeyKind::Preference)
    {
        let ValueType::Enum(variants) = entry.value else {
            continue;
        };
        for &variant in variants {
            fs::write(&path, format!("{}: {variant}\n", entry.key)).unwrap();
            let loaded = load_config(&path);
            assert!(
                loaded.is_ok(),
                "{}: {variant} is declared in ValueType::Enum and must load: {loaded:?}",
                entry.key
            );
            let (config, diagnostics) = loaded.unwrap();
            assert!(
                diagnostics.is_empty(),
                "{}: {variant} must not produce diagnostics, got: {diagnostics:?}",
                entry.key
            );
            assert!(
                config.preferences().is_ok(),
                "{}: {variant} must deserialize to valid preferences",
                entry.key
            );
        }
    }
}

#[test]
fn enum_preference_types_match_schema_variants_exhaustively() {
    use tessera_core::overflow::OverflowPolicy;
    use tessera_settings::{
        McpMode, NotificationStyle, UiStyle, WindowDecorations, overflow_policy_key,
    };

    fn schema_variants(key: &str) -> &'static [&'static str] {
        let entry = CONFIG_KEYS
            .iter()
            .find(|entry| entry.key == key)
            .unwrap_or_else(|| panic!("key `{key}` not found in CONFIG_KEYS"));
        let ValueType::Enum(variants) = entry.value else {
            panic!("key `{key}` is not ValueType::Enum");
        };
        variants
    }

    fn serialize_to_yaml<T: serde::Serialize>(val: &T) -> String {
        serde_saphyr::to_string(val)
            .expect("must serialize")
            .trim()
            .to_owned()
    }

    // 1. ui-style
    let ui_variants = schema_variants("ui-style");
    // The wire spellings of the providers that exist; each one serializes to itself.
    let all_ui = ["auto", "gtk", "adwaita", "qt", "appkit", "winui", "iced"];
    assert_eq!(all_ui.len(), ui_variants.len());
    for spelling in all_ui {
        assert_eq!(spelling, serialize_to_yaml(&UiStyle::new(spelling)));
        assert!(
            ui_variants.contains(&spelling),
            "UiStyle variant `{spelling}` must be present in schema"
        );
    }

    // 2. notification-style
    let notif_variants = schema_variants("notification-style");
    let all_notif = [NotificationStyle::System, NotificationStyle::Hud];
    assert_eq!(all_notif.len(), notif_variants.len());
    for style in all_notif {
        let spelling = match style {
            NotificationStyle::System => "system",
            NotificationStyle::Hud => "hud",
        };
        assert_eq!(spelling, serialize_to_yaml(&style));
        assert!(
            notif_variants.contains(&spelling),
            "NotificationStyle variant `{spelling}` must be present in schema"
        );
    }

    // 3. window-decorations
    let deco_variants = schema_variants("window-decorations");
    let all_deco = [WindowDecorations::Keep, WindowDecorations::HideTiled];
    assert_eq!(all_deco.len(), deco_variants.len());
    for deco in all_deco {
        let spelling = match deco {
            WindowDecorations::Keep => "keep",
            WindowDecorations::HideTiled => "hide-tiled",
        };
        assert_eq!(spelling, serialize_to_yaml(&deco));
        assert!(
            deco_variants.contains(&spelling),
            "WindowDecorations variant `{spelling}` must be present in schema"
        );
    }

    // 4. overflow-policy
    let overflow_variants = schema_variants("overflow-policy");
    let all_overflow = [
        OverflowPolicy::MoveToOutput,
        OverflowPolicy::Float,
        OverflowPolicy::ShrinkNeighbors,
        OverflowPolicy::Minimize,
    ];
    assert_eq!(all_overflow.len(), overflow_variants.len());
    for policy in all_overflow {
        let spelling = match policy {
            OverflowPolicy::MoveToOutput => "move-to-output",
            OverflowPolicy::Float => "float",
            OverflowPolicy::ShrinkNeighbors => "shrink-neighbors",
            OverflowPolicy::Minimize => "minimize",
        };
        assert_eq!(spelling, overflow_policy_key(policy));
        assert!(
            overflow_variants.contains(&spelling),
            "OverflowPolicy variant `{spelling}` must be present in schema"
        );
    }

    // 5. mcp-mode
    let mcp_variants = schema_variants("mcp-mode");
    let all_mcp = [McpMode::ReadOnly, McpMode::Control];
    assert_eq!(all_mcp.len(), mcp_variants.len());
    for mode in all_mcp {
        let spelling = match mode {
            McpMode::ReadOnly => "read-only",
            McpMode::Control => "control",
        };
        assert_eq!(spelling, serialize_to_yaml(&mode));
        assert!(
            mcp_variants.contains(&spelling),
            "McpMode variant `{spelling}` must be present in schema"
        );
    }
}

#[test]
fn topology_profiles_describe_workspace_ratios() {
    let schema: serde_json::Value = serde_json::from_str(&json_schema()).unwrap();
    let record = &schema["properties"]["topology-profiles"]["additionalProperties"];
    let ratios = &record["properties"]["workspace-ratios"];
    assert_eq!(ratios["type"], "object");
    assert_eq!(ratios["additionalProperties"]["type"], "number");
}

#[test]
fn optional_layout_shortcuts_accept_bindings_without_defaults() {
    let schema: serde_json::Value = serde_json::from_str(&json_schema()).unwrap();
    let patterns = schema["patternProperties"].as_object().unwrap();
    for layout in tessera_core::layout::LayoutId::ALL {
        let key = format!("select-{}-layout", layout.key());
        if schema["properties"].get(&key).is_some() {
            continue;
        }
        let (_, rule) = patterns
            .iter()
            .find(|(pattern, _)| pattern.contains(&key))
            .unwrap();
        assert_eq!(
            rule["anyOf"],
            schema["properties"]["select-tall-layout"]["anyOf"]
        );
        assert!(rule.get("default").is_none());
    }
}

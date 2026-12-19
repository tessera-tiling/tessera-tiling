// SPDX-License-Identifier: GPL-3.0-or-later
//! The default configuration against the schema tables.
//!
//! Validates:
//! (1) YAML serialization and deserialization of the complete default configuration roundtrips byte-for-byte;
//! (2) unknown key preservation preserves ordering without drift (comments are not preserved: saving drops them);
//! (3) deserialization of every CONFIG_KEYS key succeeds with expected default typed values;
//! (4) custom shortcut keys serialize uniformly across line ending conventions (`\n` vs `\r\n`).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use tessera_config::persistence::{decode_config, load_config, save_config};
use tessera_config::schema::{CONFIG_KEYS, ConfigKey};
use tessera_config::{
    AppConfig, Bindings, CommandBinding, KeyBinding, RawValue, ValueType, validate_raw_value,
};
use tessera_core::layout::LayoutId;

fn default_yaml_value(entry: &ConfigKey) -> String {
    match entry.default {
        Some(default_str) => default_str.to_string(),
        None => match entry.value {
            ValueType::Map => "{}".to_string(),
            ValueType::List => "[]".to_string(),
            ValueType::Str => "\"\"".to_string(),
            ValueType::Bool => "false".to_string(),
            ValueType::UnsignedInt { .. } => "0".to_string(),
            ValueType::Float { .. } => "0.0".to_string(),
            ValueType::Enum(variants) => variants.first().copied().unwrap_or_default().to_string(),
        },
    }
}

fn build_all_keys_yaml() -> String {
    let mut yaml = String::new();
    for entry in CONFIG_KEYS {
        let val = default_yaml_value(entry);
        yaml.push_str(&format!("{}: {}\n", entry.key, val));
    }
    yaml
}

#[test]
fn default_configuration_yaml_roundtrips_byte_for_byte() {
    let dir = tempfile::tempdir().expect("temporary directory");

    // Scenario 1: Built-in AppConfig::default() roundtrip
    let path_default_1 = dir.path().join("default_1.yml");
    let path_default_2 = dir.path().join("default_2.yml");

    let original_default = AppConfig::default();
    save_config(&path_default_1, &original_default).expect("save initial default configuration");
    let bytes_default_1 = fs::read(&path_default_1).expect("read initial default bytes");

    let (reloaded_default, diags_default) =
        load_config(&path_default_1).expect("load initial default configuration");
    assert!(
        diags_default.is_empty(),
        "default configuration produced unexpected diagnostics: {diags_default:?}"
    );
    assert_eq!(
        reloaded_default, original_default,
        "reloaded config must equal original default"
    );

    save_config(&path_default_2, &reloaded_default).expect("save reloaded default configuration");
    let bytes_default_2 = fs::read(&path_default_2).expect("read reloaded default bytes");

    assert_eq!(
        bytes_default_1, bytes_default_2,
        "AppConfig::default() YAML serialization must be byte-for-byte identical across roundtrips"
    );

    // Scenario 2: Complete document containing every CONFIG_KEYS key
    let all_keys_yaml = build_all_keys_yaml();
    let (config_all, diags_all) = decode_config(&all_keys_yaml, Path::new("all_keys.yml"))
        .expect("decode every CONFIG_KEYS key");
    assert!(
        diags_all.is_empty(),
        "every CONFIG_KEYS key document produced unexpected diagnostics: {diags_all:?}"
    );

    let path_all_1 = dir.path().join("all_keys_1.yml");
    let path_all_2 = dir.path().join("all_keys_2.yml");

    save_config(&path_all_1, &config_all).expect("save initial full-key configuration");
    let bytes_all_1 = fs::read(&path_all_1).expect("read initial full-key bytes");

    let (reloaded_all, diags_all_reloaded) =
        load_config(&path_all_1).expect("reload full-key configuration");
    assert!(
        diags_all_reloaded.is_empty(),
        "reloaded full-key configuration produced unexpected diagnostics: {diags_all_reloaded:?}"
    );
    assert_eq!(
        reloaded_all, config_all,
        "reloaded full-key config must equal original decoded config"
    );

    save_config(&path_all_2, &reloaded_all).expect("save reloaded full-key configuration");
    let bytes_all_2 = fs::read(&path_all_2).expect("read reloaded full-key bytes");

    assert_eq!(
        bytes_all_1, bytes_all_2,
        "Complete full-key YAML serialization must be byte-for-byte identical across roundtrips"
    );
}

#[test]
fn unknown_keys_keep_their_order_through_a_save() {
    let yaml_unix = r#"# Top-level header comment
# Architectural metadata and notes
layouts:
  # Primary layout
  - tall
  # First unknown layout preserved in sequence order
  - custom-layout-beta
  # Secondary layout
  - wide
  # Second unknown layout preserved in sequence order
  - custom-layout-alpha

# Window dimensions
window-margin-size: 12

# Preserved unknown keys in arbitrary order with comments
# Z-entry comment
zeta-unknown-flag: 42

# A-entry comment
alpha-unknown-label: "platform-neutral"

# Nested mapping comment
beta-unknown-mapping:
  # Inner comment
  z_inner: false
  a_inner: true
"#;

    // Windows CRLF variant of identical content
    let yaml_windows = yaml_unix.replace('\n', "\r\n");

    let dir = tempfile::tempdir().expect("temporary directory");
    let path_unix = dir.path().join("config_unix.yml");
    let path_windows = dir.path().join("config_windows.yml");

    fs::write(&path_unix, yaml_unix).expect("write unix yaml");
    fs::write(&path_windows, yaml_windows).expect("write windows yaml");

    let (config_unix, diags_unix) = load_config(&path_unix).expect("load unix config");
    let (config_windows, diags_windows) = load_config(&path_windows).expect("load windows config");

    // 1. Decoded configs must be completely identical regardless of line endings
    assert_eq!(
        config_unix, config_windows,
        "Configs loaded from Unix vs Windows formatted YAML must be identical"
    );
    assert_eq!(
        diags_unix.len(),
        diags_windows.len(),
        "Diagnostic counts must match across platforms"
    );

    // 2. Unknown layouts must preserve sequence order exactly as declared
    assert_eq!(
        config_unix.unknown_layouts,
        vec![
            "custom-layout-beta".to_string(),
            "custom-layout-alpha".to_string()
        ],
        "Unknown layouts must preserve user insertion order without drift"
    );

    // 3. Unknown keys in extra must be deterministically ordered via BTreeMap
    let extra_keys_unix: Vec<&str> = config_unix.extra.keys().map(String::as_str).collect();
    let extra_keys_windows: Vec<&str> = config_windows.extra.keys().map(String::as_str).collect();

    assert_eq!(
        extra_keys_unix,
        vec![
            "alpha-unknown-label",
            "beta-unknown-mapping",
            "zeta-unknown-flag"
        ],
        "Unknown extra keys must maintain deterministic alphabetical ordering"
    );
    assert_eq!(
        extra_keys_unix, extra_keys_windows,
        "Extra keys ordering must not drift between Unix and Windows line endings"
    );

    // 4. Nested mapping keys must also be deterministically ordered
    if let Some(RawValue::Mapping(inner_map)) = config_unix.extra.get("beta-unknown-mapping") {
        let inner_keys: Vec<&str> = inner_map.keys().map(String::as_str).collect();
        assert_eq!(
            inner_keys,
            vec!["a_inner", "z_inner"],
            "Nested mapping keys must maintain deterministic alphabetical ordering"
        );
    } else {
        panic!("beta-unknown-mapping was not parsed as a RawValue::Mapping");
    }

    // 5. Serialization of both configs produces byte-for-byte identical output
    let path_unix_out = dir.path().join("out_unix.yml");
    let path_windows_out = dir.path().join("out_windows.yml");

    save_config(&path_unix_out, &config_unix).expect("save unix config");
    save_config(&path_windows_out, &config_windows).expect("save windows config");

    let bytes_unix_out = fs::read(&path_unix_out).expect("read unix saved bytes");
    let bytes_windows_out = fs::read(&path_windows_out).expect("read windows saved bytes");

    assert_eq!(
        bytes_unix_out, bytes_windows_out,
        "Saved configuration bytes must be byte-for-byte identical regardless of input platform format"
    );

    // 6. Reloading saved file preserves identical config, unknown layouts, and unknown extra keys
    let (reloaded_out, _) = load_config(&path_unix_out).expect("reload saved configuration");
    assert_eq!(reloaded_out, config_unix);
    assert_eq!(reloaded_out.unknown_layouts, config_unix.unknown_layouts);
    assert_eq!(reloaded_out.extra, config_unix.extra);
}

#[test]
fn deserialize_every_documented_key_with_default_types() {
    // 1. Build document containing every CONFIG_KEYS key
    let all_yaml = build_all_keys_yaml();
    let (config, diagnostics) =
        decode_config(&all_yaml, Path::new("all_keys.yml")).expect("decode every CONFIG_KEYS key");

    assert!(
        diagnostics.is_empty(),
        "Unexpected diagnostics when deserializing every CONFIG_KEYS key: {diagnostics:?}"
    );

    // 2. Validate decoded core settings fields have expected typed default values
    assert_eq!(config.window_max_count, 0);
    assert!(config.tiling_enabled);
    assert_eq!(
        config.layouts,
        vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column
        ]
    );
    assert!(!config.window_margins);
    assert!(!config.smart_window_margins);
    assert_eq!(config.window_margin_size, 0);
    assert_eq!(config.window_minimum_width, 0);
    assert_eq!(config.window_minimum_height, 0);
    assert!(config.floating.is_empty());
    assert!(config.floating_is_blacklist);
    assert!(config.float_small_windows);
    assert_eq!(config.small_window_size, 500);
    assert_eq!(config.screen_padding_top, 0);
    assert_eq!(config.screen_padding_right, 0);
    assert_eq!(config.screen_padding_bottom, 0);
    assert_eq!(config.screen_padding_left, 0);

    // 4. Validate decoded Bindings fields have expected typed default values
    let bindings = config
        .bindings()
        .expect("decode Bindings from full-keys configuration");
    let default_bindings = Bindings::default();
    assert_eq!(bindings.mod1, default_bindings.mod1);
    assert_eq!(bindings.mod2, default_bindings.mod2);
    assert_eq!(bindings.mod3, Some(vec![]));
    assert_eq!(bindings.mod4, Some(vec![]));
    assert_eq!(bindings.commands, default_bindings.commands);

    // 5. Validate individual deserialization and validation of every single key
    for entry in CONFIG_KEYS {
        let val_yaml = default_yaml_value(entry);
        let single_yaml = format!("{}: {}\n", entry.key, val_yaml);
        let result = decode_config(&single_yaml, Path::new("single.yml"));
        assert!(
            result.is_ok(),
            "Single key '{}' must decode cleanly from default YAML '{}': {:?}",
            entry.key,
            val_yaml,
            result.err()
        );

        let parsed: BTreeMap<String, RawValue> = serde_saphyr::from_str(&single_yaml)
            .unwrap_or_else(|err| panic!("Parse raw value for key '{}': {err}", entry.key));
        let raw = parsed
            .get(entry.key)
            .unwrap_or_else(|| panic!("Key '{}' present in parsed mapping", entry.key));
        validate_raw_value(entry.key, raw).unwrap_or_else(|err| {
            panic!("Key '{}' must validate against schema: {err}", entry.key)
        });
    }
}

#[test]
fn custom_shortcut_keys_serialize_uniformly_across_line_endings() {
    let yaml_lf = r#"cycle-layout:
  mod: mod1
  key: space
cycle-layout-backward:
  mod: mod1
  key: i
focus-screen-1:
  mod: mod1
  key: w
throw-screen-1:
  mod: mod2
  key: w
shrink-main:
  mod: mod1
  key: h
expand-main:
  mod: mod1
  key: l
enable-tiling: false
disable-tiling: false
custom-terminal-binding:
  mod: mod2
  key: Return
"#;

    let yaml_crlf = yaml_lf.replace('\n', "\r\n");

    let dir = tempfile::tempdir().expect("temporary directory");
    let path_lf = dir.path().join("shortcuts_lf.yml");
    let path_crlf = dir.path().join("shortcuts_crlf.yml");

    fs::write(&path_lf, yaml_lf).expect("write lf shortcuts");
    fs::write(&path_crlf, yaml_crlf).expect("write crlf shortcuts");

    let (config_lf, diags_lf) = load_config(&path_lf).expect("load lf shortcuts");
    let (config_crlf, diags_crlf) = load_config(&path_crlf).expect("load crlf shortcuts");

    // 1. Both configs and diagnostics must be identical
    assert_eq!(config_lf, config_crlf);
    assert_eq!(diags_lf, diags_crlf);

    // 2. Both bindings views must match and decode custom values
    let bindings_lf = config_lf.bindings().expect("decode lf bindings");
    let bindings_crlf = config_crlf.bindings().expect("decode crlf bindings");
    assert_eq!(bindings_lf, bindings_crlf);

    assert_eq!(
        bindings_lf.commands.get("shrink-main"),
        Some(&CommandBinding::Key(KeyBinding {
            modifier: "mod1".into(),
            key: "h".into(),
        }))
    );
    assert_eq!(
        bindings_lf.commands.get("enable-tiling"),
        Some(&CommandBinding::Disabled)
    );

    // 3. Serialize both configurations to disk
    let path_out_lf = dir.path().join("saved_from_lf.yml");
    let path_out_crlf = dir.path().join("saved_from_crlf.yml");

    save_config(&path_out_lf, &config_lf).expect("save lf config");
    save_config(&path_out_crlf, &config_crlf).expect("save crlf config");

    let bytes_out_lf = fs::read(&path_out_lf).expect("read saved lf bytes");
    let bytes_out_crlf = fs::read(&path_out_crlf).expect("read saved crlf bytes");

    // 4. Output files must be byte-for-byte identical
    assert_eq!(
        bytes_out_lf, bytes_out_crlf,
        "Saved YAML bytes must be byte-for-byte identical regardless of input CRLF vs LF formatting"
    );

    // 5. Output must use canonical LF line endings, zero CRLF occurrences
    let text_out = String::from_utf8(bytes_out_lf).expect("valid utf-8 serialization");
    assert!(
        !text_out.contains("\r\n"),
        "Serialized YAML must not contain CRLF line endings"
    );
    assert!(
        text_out.contains('\n'),
        "Serialized YAML must contain standard LF line endings"
    );

    // 6. Mutate bindings programmatically and verify re-serialization uniformity
    let mut mutated_config = config_lf.clone();
    let mut updated_bindings = bindings_lf.clone();
    updated_bindings.commands.insert(
        "focus-screen-2".to_string(),
        CommandBinding::Key(KeyBinding {
            modifier: "mod1".into(),
            key: "e".into(),
        }),
    );
    mutated_config
        .set_bindings(&updated_bindings)
        .expect("set_bindings succeeds");

    let path_mutated = dir.path().join("mutated.yml");
    save_config(&path_mutated, &mutated_config).expect("save mutated bindings");

    let bytes_mutated = fs::read(&path_mutated).expect("read mutated bytes");
    let text_mutated = String::from_utf8(bytes_mutated).expect("valid utf-8 mutated serialization");
    assert!(
        !text_mutated.contains("\r\n"),
        "Mutated serialization must not contain CRLF"
    );
    assert!(
        text_mutated.contains("focus-screen-2"),
        "Mutated serialization must contain updated binding"
    );

    let (reloaded_mutated, diags_mutated) =
        load_config(&path_mutated).expect("load mutated configuration");
    assert_eq!(
        reloaded_mutated
            .bindings()
            .expect("bindings")
            .commands
            .get("focus-screen-2"),
        Some(&CommandBinding::Key(KeyBinding {
            modifier: "mod1".into(),
            key: "e".into(),
        }))
    );
    assert_eq!(diags_mutated.len(), diags_lf.len());
}

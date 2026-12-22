// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic contract tests for YAML round-trip and unknown-key preservation.
//!
//! Two invariants under test:
//!
//! 1. Unknown extension keys survive a typed-field mutation and `save_config`,
//!    arriving in `AppConfig::extra` with their original YAML types and generating
//!    an `error-config-unsupported-key` diagnostic on each load.
//! 2. An out-of-range typed value (a negative integer for a pixel-count field)
//!    returns `ConfigError::Parse` and leaves the target file byte-identical.

use std::collections::BTreeMap;
use std::fs;

use tessera_config::{ConfigDiagnostic, ConfigError, RawValue, load_config, save_config};

/// Fluent id the codec emits for every key it cannot decode.
const UNSUPPORTED_KEY_ID: &str = "error-config-unsupported-key";

#[test]
fn unknown_key_survives_typed_field_mutation_and_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");

    // A minimal YAML document using raw string syntax (`r#...#`) to prevent
    // escape-sequence indentation flattening: one known typed field and two
    // unknown extension keys (one scalar string, one nested mapping with a
    // sequence inside).
    let yaml = r#"window-margin-size: 8
x-future-string: preserved
x-future-nested:
  flag: true
  items:
    - 1
    - 2
"#;

    fs::write(&path, yaml).unwrap();

    let (mut config, diagnostics) = load_config(&path).unwrap();

    // Typed field decoded correctly from YAML.
    assert_eq!(config.window_margin_size, 8);

    // Scalar unknown key stored as a YAML string.
    assert_eq!(
        config.extra.get("x-future-string"),
        Some(&RawValue::String("preserved".into())),
        "scalar unknown key must be in extra"
    );

    // Nested unknown key stored with its full YAML structure preserved.
    let expected_nested = {
        let mut inner = BTreeMap::new();
        inner.insert("flag".into(), RawValue::Bool(true));
        inner.insert(
            "items".into(),
            RawValue::Sequence(vec![RawValue::Integer(1), RawValue::Integer(2)]),
        );
        RawValue::Mapping(inner)
    };
    assert_eq!(
        config.extra.get("x-future-nested"),
        Some(&expected_nested),
        "nested unknown key must be in extra with original types"
    );

    // Each unrecognised top-level key yields exactly one unsupported-key diagnostic.
    let unsupported: Vec<&ConfigDiagnostic> = diagnostics
        .iter()
        .filter(|d| d.code == UNSUPPORTED_KEY_ID)
        .collect();
    assert_eq!(
        unsupported.len(),
        2,
        "expected one diagnostic per unknown key: {diagnostics:?}"
    );
    let diag_count = diagnostics.len();

    // Mutate a typed field; unknown keys must survive the full save + reload cycle.
    config.window_margin_size = 42;
    save_config(&path, &config).unwrap();

    let (reloaded, reload_diagnostics) = load_config(&path).unwrap();

    assert_eq!(
        reloaded.window_margin_size, 42,
        "typed field must reflect mutation after save"
    );
    assert_eq!(
        reloaded.extra.get("x-future-string"),
        Some(&RawValue::String("preserved".into())),
        "scalar unknown key must survive save"
    );
    assert_eq!(
        reloaded.extra.get("x-future-nested"),
        Some(&expected_nested),
        "nested unknown key must survive save with original types"
    );
    // Diagnostic count is stable: unknown keys are still reported after reload.
    assert_eq!(
        reload_diagnostics.len(),
        diag_count,
        "diagnostic count must not change across save/reload"
    );
}

#[test]
fn unknown_extension_boolean_key_types_survive_save_to_another_file() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.yml");
    let destination = dir.path().join("destination.yml");

    fs::write(
        &source,
        "x-future-true:\n  key: true\nx-future-false:\n  key: false\n",
    )
    .unwrap();

    let (config, _) = load_config(&source).unwrap();
    for (extension, expected) in [
        ("x-future-true", RawValue::Bool(true)),
        ("x-future-false", RawValue::Bool(false)),
    ] {
        let mut expected_mapping = BTreeMap::new();
        expected_mapping.insert("key".into(), expected);
        assert_eq!(
            config.extra.get(extension),
            Some(&RawValue::Mapping(expected_mapping)),
            "unknown extension values must retain their YAML boolean type"
        );
    }

    save_config(&destination, &config).unwrap();
    let (reloaded, _) = load_config(&destination).unwrap();
    assert_eq!(
        reloaded.extra.get("x-future-true"),
        config.extra.get("x-future-true")
    );
    assert_eq!(
        reloaded.extra.get("x-future-false"),
        config.extra.get("x-future-false")
    );
}

/// No configuration key picks the window-manager backend: the session does. A
/// `backend` key naming an X11 window manager Tessera does not serve is an
/// unknown key like any other: reported on every load and kept through a save.
#[test]
fn a_backend_key_naming_an_unserved_x11_window_manager_is_reported_and_kept() {
    let reported = |diagnostics: &[ConfigDiagnostic]| {
        diagnostics
            .iter()
            .filter(|d| d.code == UNSUPPORTED_KEY_ID && d.field.as_deref() == Some("backend"))
            .count()
    };
    for value in ["mutter", "kwin_x11", "kwin"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.yml");
        fs::write(&path, format!("window-margin-size: 8\nbackend: {value}\n")).unwrap();
        let kept = Some(RawValue::String(value.into()));

        let (mut config, diagnostics) = load_config(&path).unwrap();
        assert_eq!(reported(&diagnostics), 1, "{value}: {diagnostics:?}");
        assert_eq!(config.extra.get("backend").cloned(), kept, "{value}");

        config.window_margin_size = 42;
        save_config(&path, &config).unwrap();
        let (reloaded, diagnostics) = load_config(&path).unwrap();
        assert_eq!(reloaded.window_margin_size, 42);
        assert_eq!(reloaded.extra.get("backend").cloned(), kept, "{value}");
        assert_eq!(reported(&diagnostics), 1, "{value}: {diagnostics:?}");
    }
}

#[test]
fn negative_pixel_count_returns_parse_error_and_leaves_file_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");

    // `window-margin-size` uses opt_u32 (PixelVisitor) which rejects
    // negative integers: `u32::try_from(-1_i64)` is an error.
    let invalid = b"window-margin-size: -1\n";
    fs::write(&path, invalid).unwrap();

    let err = load_config(&path).expect_err("negative pixel count must fail to load");

    assert!(
        matches!(err, ConfigError::Parse { .. }),
        "expected ConfigError::Parse for a negative pixel count, got {err:?}"
    );
    assert_eq!(
        err.message_id().as_str(),
        "error-config-parse",
        "Parse error must carry the correct Fluent id"
    );

    // `load_config` must not rewrite the file on error.
    let bytes_after = fs::read(&path).unwrap();
    assert_eq!(
        bytes_after.as_slice(),
        invalid,
        "load_config must leave the file byte-identical on parse error"
    );
}

#[test]
fn broken_configuration_reports_location_without_source_drawing() {
    for bad in ["window-max-count: ]", "window-max-count: 8px"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.yml");
        fs::write(&path, format!("# private\n{bad}\n")).unwrap();
        let ConfigError::Parse {
            message,
            line: Some(2),
            ..
        } = load_config(&path).unwrap_err()
        else {
            panic!("expected a parse error")
        };
        assert_eq!(message.lines().count(), 1);
        assert!(!message.contains(bad));
    }
}

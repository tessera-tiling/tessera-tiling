// SPDX-License-Identifier: GPL-3.0-or-later
//! Configuration compatibility contract for `tessera-config`.
//!
//! These tests pin the configuration contract: the decoded keys are exactly
//! the ones the schema names, every key Tessera does not understand
//! survives a load/save cycle, diagnostics carry i18n ids that exist in every
//! catalog, invalid values are parse errors, and defaults < file < overrides.
//!
//! Failed saves are in `save_failures.rs`; unknown-key and comment round
//! trips in `yaml_roundtrip_and_unknown_keys.rs`.

use std::collections::BTreeMap;
use std::fs;

use crate::support::{TempDir, fixture};
use std::path::PathBuf;

use tessera_config::{AppConfig, ConfigError, ConfigOverrides, RawValue, load_config, save_config};
use tessera_core::geometry::Insets;
use tessera_core::layout::LayoutId;
use tessera_core::overflow::OverflowPolicy;
use tessera_core::rules::WindowRule;
use tessera_settings::FloatingBundle;

#[test]
fn small_window_size_nonpositive_uses_upstream_default() {
    let dir = TempDir::new("small-window-size");
    let path = dir.join("config.yml");
    for value in ["0", "-1", "-1.0"] {
        fs::write(
            &path,
            format!("small-window-size: {value}\nunknown-key: preserved\n"),
        )
        .unwrap();
        let (config, _) = load_config(&path).unwrap();
        assert_eq!(config.small_window_size, 500, "{value}");
        assert!(config.extra.contains_key("unknown-key"));
    }
}

#[test]
fn full_fixture_decodes_every_supported_key() {
    let (config, diagnostics) = load_config(&fixture("full-config.yml")).expect("valid fixture");

    assert!(diagnostics.is_empty(), "unexpected {diagnostics:?}");

    // Layout order is user-visible order, so it must survive decoding.
    assert_eq!(
        config.layouts,
        vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column,
            LayoutId::MiddleWide,
        ]
    );
    assert!(config.unknown_layouts.is_empty());

    assert!(config.window_margins);
    assert!(config.smart_window_margins);
    assert_eq!(config.window_margin_size, 8);
    assert_eq!(config.window_minimum_width, 200);
    assert_eq!(config.window_minimum_height, 150);

    // `floating` accepts both the plain bundle id and the detailed form.
    assert_eq!(
        config.floating,
        vec![
            FloatingBundle {
                enabled: true,
                bundle_id: "com.apple.Safari".to_owned(),
                window_titles: Vec::new(),
                open_in_main: false,
                open_fullscreen: false,
                sticky: false,
                float_placement: None,
            },
            FloatingBundle {
                enabled: true,
                bundle_id: "org.mozilla.firefox".to_owned(),
                window_titles: vec!["Dialog".to_owned()],
                open_in_main: false,
                open_fullscreen: false,
                sticky: false,
                float_placement: None,
            },
        ]
    );
    assert!(!config.floating_is_blacklist);

    assert!(!config.float_small_windows);
    assert_eq!(config.small_window_size, 640);

    let expected_padding = Insets {
        top: 24,
        right: 12,
        bottom: 8,
        left: 16,
    };
    assert_eq!(config.screen_padding(), expected_padding);
    assert_eq!(
        (config.screen_padding_top, config.screen_padding_right),
        (24, 12)
    );
    assert_eq!(
        (config.screen_padding_bottom, config.screen_padding_left),
        (8, 16)
    );

    // Paddings become the tiling area inset; the main pane knobs keep the
    // protocol-neutral defaults because the reference has no equivalent key.
    let options = config.layout_options();
    assert_eq!(options.margins, expected_padding);
    assert_eq!(options.main_pane_count, 1);
    assert!(options.main_pane_ratio > 0.0);

    assert!(config.extra.is_empty());
}

#[test]
fn unsupported_keys_are_reported_and_preserved_across_save() {
    let (config, diagnostics) = load_config(&fixture("unknown-keys.yml")).expect("valid fixture");

    assert!(
        diagnostics.iter().any(
            |diagnostic| diagnostic.code == "error-config-unsupported-key"
                && diagnostic.field.as_deref() == Some("future-unknown-key")
        ),
        "missing unsupported-key diagnostic: {diagnostics:?}"
    );

    // Keys Tessera decodes are never reported as unsupported.
    for key in [
        "layouts",
        "window-margins",
        "small-window-size",
        "mod1",
        "mod2",
        "cycle-layout",
        "window-max-count",
        "window-resize-step",
        "mouse-follows-focus",
        "enables-layout-hud",
        "hide-menu-bar-icon",
        "disable-padding-on-builtin-display",
    ] {
        assert!(
            !diagnostics.iter().any(
                |diagnostic| diagnostic.code == "error-config-unsupported-key"
                    && diagnostic.field.as_deref() == Some(key)
            ),
            "decoded key {key} was reported as unsupported: {diagnostics:?}"
        );
    }

    // Values keep their type and nesting.
    assert_eq!(
        config.extra.get("mod1"),
        Some(&RawValue::Sequence(vec![
            RawValue::String("option".to_owned()),
            RawValue::String("shift".to_owned()),
        ]))
    );
    assert_eq!(
        config.extra.get("cycle-layout"),
        Some(&RawValue::Mapping(BTreeMap::from([
            ("mod".to_owned(), RawValue::String("mod1".to_owned())),
            ("key".to_owned(), RawValue::String("space".to_owned())),
        ])))
    );
    assert_eq!(config.window_max_count, 0);
    assert!(!config.extra.contains_key("window-max-count"));
    assert_eq!(
        config.extra.get("future-unknown-key"),
        Some(&RawValue::Mapping(BTreeMap::from([
            (
                "list".to_owned(),
                RawValue::Sequence(vec![
                    RawValue::String("a".to_owned()),
                    RawValue::Integer(2),
                    RawValue::Float(3.5),
                    RawValue::Bool(true),
                    RawValue::Null,
                ]),
            ),
            (
                "map".to_owned(),
                RawValue::Mapping(BTreeMap::from([(
                    "inner".to_owned(),
                    RawValue::String("value".to_owned()),
                )])),
            ),
        ])))
    );

    let directory = TempDir::new("unsupported-keys");
    let target = directory.join("config.yml");
    save_config(&target, &config).expect("save preserved configuration");

    let (reloaded, reloaded_diagnostics) = load_config(&target).expect("reloaded configuration");
    assert_eq!(reloaded, config);
    assert_eq!(reloaded.extra, config.extra);
    assert_eq!(reloaded_diagnostics.len(), diagnostics.len());
}

#[test]
fn unknown_layout_keys_are_diagnostics_and_are_preserved() {
    let (config, diagnostics) = load_config(&fixture("unknown-keys.yml")).expect("valid fixture");

    let diagnostic = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code == "error-config-unknown-layout")
        .expect("unknown layout diagnostic");

    assert_eq!(diagnostic.field.as_deref(), Some("layouts"));
    assert!(
        diagnostic.detail.contains("not-a-layout"),
        "detail {detail:?} names the offending key",
        detail = diagnostic.detail
    );

    // Decoding is partial by design: known layouts keep their order.
    assert_eq!(config.layouts, vec![LayoutId::Tall]);
    assert_eq!(config.unknown_layouts, vec!["not-a-layout".to_owned()]);

    let directory = TempDir::new("unknown-layout");
    let target = directory.join("config.yml");
    save_config(&target, &config).expect("save configuration with an unknown layout");

    let (reloaded, reloaded_diagnostics) = load_config(&target).expect("reloaded configuration");
    assert_eq!(reloaded.layouts, vec![LayoutId::Tall]);
    assert_eq!(reloaded.unknown_layouts, vec!["not-a-layout".to_owned()]);
    assert!(
        reloaded_diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "error-config-unknown-layout"),
        "diagnostic repeats after a save: {reloaded_diagnostics:?}"
    );
}

#[test]
fn precedence_is_defaults_then_file_then_override() {
    let defaults = AppConfig::default();
    let (from_file, diagnostics) = load_config(&fixture("precedence.yml")).expect("valid fixture");
    assert!(diagnostics.is_empty(), "unexpected {diagnostics:?}");

    // Built-in defaults follow shipped default document.
    assert_eq!(
        defaults.layouts,
        vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column,
        ]
    );
    assert!(!defaults.window_margins);
    assert!(!defaults.smart_window_margins);
    assert_eq!(defaults.window_margin_size, 0);
    assert_eq!(defaults.window_minimum_width, 0);
    assert_eq!(defaults.window_minimum_height, 0);
    assert!(defaults.floating.is_empty());
    assert!(defaults.floating_is_blacklist);
    assert!(defaults.float_small_windows);
    assert_eq!(defaults.small_window_size, 500);
    assert_eq!(defaults.screen_padding(), Insets::default());
    assert!(defaults.extra.is_empty());

    // The file overrides some keys and inherits defaults for the rest.
    assert_eq!(from_file.layouts, vec![LayoutId::Column]);
    assert!(!from_file.window_margins);
    assert_eq!(from_file.window_margin_size, 12);
    assert_eq!(from_file.small_window_size, 300);
    assert_eq!(from_file.screen_padding_top, 20);
    assert_eq!(
        from_file.window_minimum_width,
        defaults.window_minimum_width
    );
    assert_eq!(from_file.floating, defaults.floating);
    assert_eq!(
        from_file.screen_padding_right,
        defaults.screen_padding_right
    );

    // Explicit caller overrides win over both.
    let mut config = from_file;
    config.apply_overrides(&ConfigOverrides {
        window_margins: Some(true),
        window_margin_size: Some(20),
        ..ConfigOverrides::default()
    });

    assert!(config.window_margins);
    assert_eq!(config.window_margin_size, 20);
    // Keys absent from the override keep the file value, not the default.
    assert_eq!(config.layouts, vec![LayoutId::Column]);
    assert_eq!(config.small_window_size, 300);
    assert_eq!(config.screen_padding_top, 20);

    // An override that names one key leaves the others alone.
    config.apply_overrides(&ConfigOverrides {
        window_margin_size: Some(9),
        ..ConfigOverrides::default()
    });
    assert!(config.window_margins);
    assert_eq!(config.window_margin_size, 9);
    assert_eq!(config.layouts, vec![LayoutId::Column]);
}

#[test]
fn successful_save_is_atomic_and_round_trips() {
    let directory = TempDir::new("save-round-trip");
    let target = directory.join("config.yml");
    let config = AppConfig {
        layouts: vec![LayoutId::Bsp, LayoutId::WidescreenTallRight],
        window_margins: true,
        window_margin_size: 6,
        floating: vec![FloatingBundle {
            enabled: true,
            bundle_id: "firefox".to_owned(),
            window_titles: vec!["Open File".to_owned()],
            open_in_main: false,
            open_fullscreen: false,
            sticky: false,
            float_placement: None,
        }],
        screen_padding_top: 3,
        ..AppConfig::default()
    };

    save_config(&target, &config).expect("first save");

    // No temporary file survives a successful save.
    assert_eq!(directory.entries(), vec!["config.yml".to_owned()]);

    let (reloaded, diagnostics) = load_config(&target).expect("reloaded configuration");
    assert!(diagnostics.is_empty(), "unexpected {diagnostics:?}");
    assert_eq!(reloaded, config);

    // A second save replaces the file instead of appending to it.
    let updated = AppConfig {
        window_margin_size: 9,
        ..reloaded
    };
    save_config(&target, &updated).expect("second save");
    let (reloaded_again, _) = load_config(&target).expect("reloaded configuration");
    assert_eq!(reloaded_again, updated);
    assert_eq!(directory.entries(), vec!["config.yml".to_owned()]);
}

#[test]
fn missing_file_is_reported_and_empty_documents_fall_back_to_defaults() {
    let directory = TempDir::new("missing");
    let missing = directory.join("absent.yml");

    let error = load_config(&missing).expect_err("a missing file is reported, not invented");
    assert!(
        matches!(error, ConfigError::NotFound { .. }),
        "expected not found, got {error:?}"
    );
    assert_eq!(error.message_id().as_str(), "error-config-missing-file");

    // An existing but empty document is a configuration that says nothing:
    // defaults apply and no diagnostic is emitted.
    let empty = directory.join("empty.yml");
    fs::write(&empty, b"").expect("seed empty file");
    let (config, diagnostics) = load_config(&empty).expect("empty document is valid");
    assert_eq!(config, AppConfig::default());
    assert!(diagnostics.is_empty());

    let comments = fixture("comments-only.yml");
    let (commented, diagnostics) = load_config(&comments).expect("comment-only document is valid");
    assert_eq!(commented, AppConfig::default());
    assert!(diagnostics.is_empty());
}

#[test]
fn diagnostics_and_errors_carry_ids_that_exist_in_every_catalog() {
    let (_, diagnostics) = load_config(&fixture("unknown-keys.yml")).expect("valid fixture");
    assert!(!diagnostics.is_empty());

    for locale in tessera_i18n::shipped_locales() {
        let catalog_ftl = tessera_i18n::manifest::catalog_source(locale)
            .unwrap_or_else(|| panic!("catalog for {locale} must be embedded"));
        let catalog_keys = tessera_i18n::manifest::message_ids(catalog_ftl);

        for diagnostic in &diagnostics {
            assert!(
                catalog_keys.contains(&diagnostic.code),
                "diagnostic id {} is missing from {locale} catalog",
                diagnostic.code
            );
        }

        for error in [
            ConfigError::NotFound {
                path: PathBuf::from("missing.yml"),
            },
            ConfigError::Read {
                path: PathBuf::from("unreadable.yml"),
                source: std::io::Error::other("denied"),
            },
            ConfigError::Parse {
                line: None,
                path: PathBuf::from("broken.yml"),
                message: "unexpected document".to_owned(),
            },
            ConfigError::Serialize {
                message: "boom".to_owned(),
            },
            ConfigError::Save {
                path: PathBuf::from("target.yml"),
                source: std::io::Error::other("denied"),
            },
            ConfigError::NotEditableInPlace,
            ConfigError::SavedUnsynced {
                path: PathBuf::from("target.yml"),
                source: std::io::Error::other("denied"),
                text: String::new(),
            },
            ConfigError::ChangedDuringSave {
                path: PathBuf::from("target.yml"),
            },
        ] {
            assert!(
                catalog_keys.contains(error.message_id().as_str()),
                "{error:?} id {} is missing from {locale} catalog",
                error.message_id().as_str()
            );
        }
    }
}

#[test]
fn invalid_values_are_parse_errors_rather_than_silent_coercions() {
    let directory = TempDir::new("invalid-values");

    let cases = [
        ("window-margin-size: -1\n", "negative pixel count"),
        ("window-margin-size: 1.5\n", "fractional pixel count"),
        ("small-window-size: 4294967296\n", "pixel count above u32"),
        (
            "window-margins: sometimes\n",
            "boolean from a free-form string",
        ),
        ("layouts: tall\n", "layout list as a scalar"),
    ];

    for (body, label) in cases {
        let target = directory.join("config.yml");
        fs::write(&target, body).expect("seed invalid document");

        let error = load_config(&target).expect_err("value must be rejected");
        assert!(
            matches!(error, ConfigError::Parse { .. }),
            "{label} should be a parse error, got {error:?}"
        );
        assert_eq!(
            fs::read_to_string(&target).expect("read back"),
            body,
            "{label} must not be rewritten"
        );
    }
}

#[test]
fn rule_set_reflects_the_decoded_window_rules() {
    let (config, _) = load_config(&fixture("full-config.yml")).expect("valid fixture");

    let rules = config.rule_set();

    assert_eq!(
        rules.floating_rules,
        vec![
            WindowRule::new("com.apple.Safari"),
            WindowRule::with_titles("org.mozilla.firefox", ["Dialog"]),
        ]
    );
    assert!(!rules.floating_is_blacklist);
    assert!(!rules.float_small_windows);
    assert_eq!(rules.small_window_size, 640);
    assert_eq!(rules.window_minimum_width, 200);
    assert_eq!(rules.window_minimum_height, 150);

    // The rule defaults match shipped document, key for key, and
    // keep the application's own windows floating.
    let default_rules = AppConfig::default().rule_set();
    assert_eq!(
        default_rules.floating_rules,
        vec![
            WindowRule::new("tessera"),
            WindowRule::new("app.tesseratiling.Tessera"),
            WindowRule::new("preferences_preview"),
        ]
    );
    assert!(default_rules.floating_is_blacklist);
    assert!(default_rules.float_small_windows);
    assert_eq!(default_rules.small_window_size, 500);
    assert_eq!(default_rules.window_minimum_width, 0);
    assert_eq!(default_rules.window_minimum_height, 0);
}

#[test]
fn overflow_policy_defaults_to_move_to_output_and_round_trips() {
    // The default is the one policy that never loses a window: it looks for
    // room elsewhere and only floats as a last resort.

    let policies = [
        (OverflowPolicy::MoveToOutput, "move-to-output"),
        (OverflowPolicy::Float, "float"),
        (OverflowPolicy::ShrinkNeighbors, "shrink-neighbors"),
        (OverflowPolicy::Minimize, "minimize"),
    ];

    for (policy, key) in policies {
        let temp = TempDir::new("overflow-policy");
        let path = temp.join("config.yml");
        fs::write(&path, format!("overflow-policy: {key}\n")).expect("write config");

        let (config, diagnostics) = load_config(&path).expect("load config");
        assert!(
            diagnostics.is_empty(),
            "unexpected diagnostics for {key}: {diagnostics:?}"
        );
        assert_eq!(
            config
                .preferences()
                .expect("parse preferences")
                .overflow_policy,
            policy,
            "policy {key}"
        );

        // Writing it back keeps the same spelling.
        let (mut config, _) = load_config(&path).expect("reload config");
        let mut preferences = config.preferences().expect("parse preferences");
        preferences.overflow_policy = policy;
        config
            .set_preferences(&preferences)
            .expect("update preferences");
        save_config(&path, &config).expect("save config");

        let saved = fs::read_to_string(&path).expect("read saved config");
        assert!(
            saved.contains(&format!("overflow-policy: {key}")),
            "saved config lost {key}: {saved}"
        );

        let (reloaded, _) = load_config(&path).expect("reload saved config");
        assert_eq!(
            reloaded
                .preferences()
                .expect("parse reloaded preferences")
                .overflow_policy,
            policy,
            "round trip for {key}"
        );
    }
}

#[test]
fn overflow_hud_warning_defaults_to_disabled() {
    // The HUD warning is opt-in: a silent policy change never interrupts.

    let temp = TempDir::new("overflow-hud-warning");
    let path = temp.join("config.yml");
    fs::write(&path, "overflow-hud-warning: true\n").expect("write config");

    let (config, diagnostics) = load_config(&path).expect("load config");
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
    assert!(
        config
            .preferences()
            .expect("parse preferences")
            .overflow_hud_warning
    );
}

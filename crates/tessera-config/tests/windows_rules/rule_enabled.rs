// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-rule `enabled` switch of `floating` and `workspace-assignments`
//! rows: absent means enabled, only a disabled rule writes the field, and
//! everything else a row holds survives a save.

use tessera_config::{AppConfig, RawValue, WINDOW_WORKSPACES_KEY, load_config, save_config};
use tessera_core::model::{ApplicationIdentity, WindowRole};
use tessera_settings::FloatingBundle;

use crate::support::TempConfig;

fn load(text: &str) -> (AppConfig, std::path::PathBuf, tempfile::TempDir) {
    let temp = TempConfig::with(text);
    let (config, diagnostics) = temp.load();
    assert!(
        !diagnostics.iter().any(|d| d
            .field
            .as_deref()
            .is_some_and(|field| field.ends_with(".enabled"))),
        "`enabled` is a known field: {diagnostics:?}"
    );

    (config, temp.path, temp.dir)
}

fn saved(config: &AppConfig, path: &std::path::Path) -> String {
    save_config(path, config).unwrap();
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn an_absent_field_means_enabled_and_is_not_written_back() {
    let (config, path, _dir) = load(
        "floating:\n  - Safari\n  - id: Mail\n    window-titles: [Inbox]\nworkspace-assignments:\n  - id: Browser\n    workspace: 1\n",
    );
    assert!(config.floating.iter().all(|bundle| bundle.enabled));
    assert!(
        config
            .window_rule_groups()
            .concat()
            .iter()
            .all(|rule| rule.enabled)
    );
    assert!(config.window_workspaces().iter().all(|rule| rule.enabled));

    let text = saved(&config, &path);
    assert!(
        !text.contains("enabled"),
        "no churn for enabled rules:\n{text}"
    );
}

#[test]
fn a_disabled_floating_rule_is_persisted_and_read_back() {
    let (mut config, path, _dir) = load("floating:\n  - Safari\n  - Mail\n");
    config.floating[1].enabled = false;

    let text = saved(&config, &path);
    assert!(text.contains("enabled: false"), "{text}");
    let (back, _) = load_config(&path).unwrap();
    assert_eq!(
        back.floating
            .iter()
            .map(|bundle| (bundle.bundle_id.as_str(), bundle.enabled))
            .collect::<Vec<_>>(),
        [("Safari", true), ("Mail", false)]
    );
    assert!(
        back.window_rule_groups().concat()[1..]
            .iter()
            .all(|rule| !rule.enabled)
    );
    assert!(back.window_rule_groups().concat()[0].enabled);

    // Turning it back on removes the field again.
    let mut back = back;
    back.floating[1].enabled = true;
    let text = saved(&back, &path);
    assert!(!text.contains("enabled"), "{text}");
}

#[test]
fn a_disabled_floating_rule_keeps_its_unknown_keys_and_titles() {
    let (mut config, path, _dir) = load(
        "floating:\n  - id: Mail\n    window-titles: [Inbox]\n    role: dialog\n    future-option: keep-me\n",
    );
    config.floating[0].enabled = false;
    let text = saved(&config, &path);
    assert!(text.contains("future-option: keep-me"), "{text}");
    assert!(text.contains("role: dialog"), "{text}");
    assert!(text.contains("enabled: false"), "{text}");

    let (mut back, _) = load_config(&path).unwrap();
    assert!(!back.floating[0].enabled);
    assert_eq!(back.floating[0].window_titles, ["Inbox"]);
    back.floating[0].enabled = true;
    let text = saved(&back, &path);
    assert!(text.contains("future-option: keep-me"), "{text}");
    assert!(!text.contains("enabled"), "{text}");
}

#[test]
fn a_plain_rule_turned_off_is_written_as_a_mapping() {
    let mut config = AppConfig::default();
    config.floating.push(FloatingBundle {
        bundle_id: "Safari".into(),
        window_titles: Vec::new(),
        enabled: false,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    });
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let text = saved(&config, &path);
    assert!(
        text.contains("id: Safari") && text.contains("enabled: false"),
        "{text}"
    );
    let (back, _) = load_config(&path).unwrap();
    assert_eq!(back.floating, config.floating);
}

#[test]
fn a_disabled_floating_rule_leaves_the_projected_rule_set() {
    let (mut config, _path, _dir) = load("floating:\n  - Safari\n  - Mail\n");
    config.floating[0].enabled = false;
    let rules = config.rule_set();

    let safari = ApplicationIdentity {
        wm_class: Some("Safari".into()),
        ..ApplicationIdentity::new()
    };
    let mail = ApplicationIdentity {
        wm_class: Some("Mail".into()),
        ..ApplicationIdentity::new()
    };
    assert!(!rules.matches_identity(&safari, WindowRole::Normal, None));
    assert!(rules.matches_identity(&mail, WindowRole::Normal, None));
}

#[test]
fn workspace_assignment_switch_round_trips_with_unknown_fields() {
    let (config, path, _dir) = load(
        "workspace-assignments:\n  - id: Browser\n    workspace: 1\n    future-option: a\n  - id: Mail\n    workspace: 2\n    enabled: false\n    future-option: b\n",
    );
    let mut rules = config.window_workspaces();
    assert_eq!(
        rules.iter().map(|rule| rule.enabled).collect::<Vec<_>>(),
        [true, false]
    );

    rules[0].enabled = false;
    rules[1].enabled = true;
    let mut config = config;
    assert!(config.set_window_workspaces(&rules));
    let text = saved(&config, &path);
    let (back, diagnostics) = load_config(&path).unwrap();
    assert_eq!(back.window_workspaces(), rules);
    assert!(
        !diagnostics
            .iter()
            .any(|d| d.field.as_deref().is_some_and(|f| f.ends_with(".enabled")))
    );

    let RawValue::Sequence(entries) = &back.extra[WINDOW_WORKSPACES_KEY] else {
        panic!("assignments");
    };
    let fields = |index: usize| match &entries[index] {
        RawValue::Mapping(fields) => fields.clone(),
        other => panic!("row {index}: {other:?}"),
    };
    assert_eq!(fields(0).get("enabled"), Some(&RawValue::Bool(false)));
    assert_eq!(
        fields(0).get("future-option"),
        Some(&RawValue::String("a".into()))
    );
    assert!(!fields(1).contains_key("enabled"), "{text}");
    assert_eq!(
        fields(1).get("future-option"),
        Some(&RawValue::String("b".into()))
    );
}

#[test]
fn an_invalid_enabled_value_on_an_assignment_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "workspace-assignments:\n  - id: Browser\n    workspace: 1\n    enabled: maybe\n",
    )
    .unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(config.window_workspaces().is_empty());
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == "error-config-invalid-workspace-assignment")
    );
}

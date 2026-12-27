// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_config::{AppConfig, WINDOW_WORKSPACES_KEY, load_config, save_config};
use tessera_core::model::WorkspaceId;
use tessera_core::rules::{
    DestinationMonitor, DestinationWorkspace, RuleDestination, StableMonitor, WorkspaceRule,
};

#[test]
fn assignments_round_trip_through_the_config_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let mut config = AppConfig::default();
    let rules = [WorkspaceRule {
        id: "editor*".into(),
        window_titles: vec!["Review".into()],
        destination: RuleDestination::named(WorkspaceId::new(2)),
        scope: None,
        enabled: true,
    }];
    assert!(config.set_window_workspaces(&rules));
    save_config(&path, &config).unwrap();
    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(loaded.window_workspaces(), rules);
}
#[test]
fn current_workspace_monitor_destination_loads_without_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "workspace-assignments:\n  - id: editor\n    monitor:\n      key: monitor-example-stable-key\n      name: DELL U2720Q\n",
    )
    .unwrap();

    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let rule = config
        .window_workspaces()
        .pop()
        .expect("current monitor rule");
    assert_eq!(rule.destination.workspace, DestinationWorkspace::Current);
    assert_eq!(
        rule.destination.monitor,
        DestinationMonitor::Stable(
            StableMonitor::new("monitor-example-stable-key", "DELL U2720Q").unwrap()
        )
    );
}

#[test]
fn named_workspace_monitor_destination_loads_without_unknown_field_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "workspace-assignments:\n  - id: editor\n    workspace: 2\n    monitor:\n      key: monitor-example-stable-key\n      name: DELL U2720Q\n",
    )
    .unwrap();

    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let rule = config
        .window_workspaces()
        .pop()
        .expect("named monitor rule");
    assert_eq!(
        rule.destination,
        RuleDestination {
            workspace: DestinationWorkspace::Named(WorkspaceId::new(2)),
            monitor: DestinationMonitor::Stable(
                StableMonitor::new("monitor-example-stable-key", "DELL U2720Q").unwrap()
            ),
        }
    );
}
#[test]
fn editing_a_destination_keeps_unknown_monitor_fields() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "workspace-assignments:\n  - id: editor\n    monitor:\n      key: foreign-monitor\n      name: Studio\n      future-option: retain\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let mut rules = config.window_workspaces();
    rules[0].set_workspace(2);
    assert!(config.set_window_workspaces(&rules));
    save_config(&path, &config).unwrap();
    assert_eq!(
        field_diagnostics(&path),
        ["workspace-assignments[0].monitor.future-option"]
    );
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("future-option: retain")
    );
}

#[test]
fn syncing_a_destination_keeps_its_foreign_identity() {
    use tessera_config::sync::{apply_shared, decode_shared, encode_shared, shared_keys};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let mut sender = AppConfig::default();
    let rule = WorkspaceRule::with_destination(
        "editor",
        RuleDestination::current_on(StableMonitor::new("foreign-monitor", "Studio").unwrap()),
    );
    assert!(sender.set_window_workspaces(std::slice::from_ref(&rule)));
    let payload = encode_shared(&shared_keys(&path, &sender).unwrap()).unwrap();
    let changes = decode_shared(&payload, &path)
        .unwrap()
        .into_iter()
        .map(|(key, value)| (key, Some(value)))
        .collect();
    let receiver = apply_shared(&path, &AppConfig::default(), &changes).unwrap();
    assert_eq!(receiver.window_workspaces(), [rule]);
}
#[test]
fn legacy_workspace_only_assignment_stays_valid_and_unchanged_when_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let source = "workspace-assignments:\n  - id: editor\n    workspace: 2\n";
    std::fs::write(&path, source).unwrap();

    let (mut config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let rules = config.window_workspaces();
    assert_eq!(
        rules[0].destination,
        RuleDestination::named(WorkspaceId::new(2))
    );
    assert!(!config.set_window_workspaces(&rules));
    save_config(&path, &config).unwrap();

    let saved = std::fs::read_to_string(path).unwrap();
    assert_eq!(saved, source);
}

/// An edit must store the number the way a reload reads it back, so the
/// session's copy equals the saved file's and an unchanged re-save is a no-op.
#[test]
fn an_edited_assignment_equals_the_config_reloaded_from_the_saved_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let mut config = AppConfig::default();
    let rules = [WorkspaceRule {
        id: "editor*".into(),
        window_titles: vec!["Review".into()],
        destination: RuleDestination::named(WorkspaceId::new(2)),
        scope: None,
        enabled: true,
    }];
    assert!(config.set_window_workspaces(&rules));
    save_config(&path, &config).unwrap();

    let (mut loaded, _) = load_config(&path).unwrap();

    assert_eq!(loaded, config);
    assert!(!loaded.set_window_workspaces(&rules));
}

#[test]
fn a_malformed_assignment_is_rejected_with_a_message() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "workspace-assignments:\n  - id: editor\n    workspace: nope\n",
    )
    .unwrap();
    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert!(loaded.window_workspaces().is_empty());
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == "error-config-invalid-workspace-assignment"
                && d.field.as_deref() == Some(WINDOW_WORKSPACES_KEY))
    );
}

#[test]
fn editing_and_removing_same_application_rules_preserves_each_extension() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "workspace-assignments:\n  - id: Browser\n    window-titles: [Work]\n    workspace: 0\n    future-option: work\n  - id: Browser\n    window-titles: [Personal]\n    workspace: 1\n    future-option: personal\n  - id: Future\n    workspace: unavailable\n    future-option: unsupported\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let mut rules = config.window_workspaces();
    rules[1].id = "Renamed".into();
    rules[1].set_workspace(2);
    config.set_window_workspaces(&rules);
    save_config(&path, &config).unwrap();
    let (config, _) = load_config(&path).unwrap();
    assert_eq!(config.window_workspaces(), rules);
    let tessera_config::RawValue::Sequence(entries) = &config.extra[WINDOW_WORKSPACES_KEY] else {
        panic!("assignments")
    };
    assert_eq!(entries.len(), 3, "unsupported entries survive an edit");
    for (entry, expected) in entries.iter().zip(["work", "personal", "unsupported"]) {
        let tessera_config::RawValue::Mapping(fields) = entry else {
            panic!("rule")
        };
        assert_eq!(
            fields.get("future-option"),
            Some(&tessera_config::RawValue::String(expected.into()))
        );
    }
    let mut config = config;
    config.set_window_workspaces(&rules[1..]);
    let tessera_config::RawValue::Sequence(entries) = &config.extra[WINDOW_WORKSPACES_KEY] else {
        panic!("assignments")
    };
    assert_eq!(entries.len(), 2);
    let tessera_config::RawValue::Mapping(fields) = &entries[0] else {
        panic!("rule")
    };
    assert_eq!(
        fields.get("future-option"),
        Some(&tessera_config::RawValue::String("personal".into()))
    );
}

/// A title chosen from an open window is saved as a literal pattern. One with
/// a `*` in it must not read back as a leftover glob, in a floating rule or in
/// an assignment.
#[test]
fn a_literal_title_pattern_with_a_star_passes_the_config_checks() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let pattern = tessera_core::rules::literal_title_pattern("*scratch*, notes");
    let mut config = AppConfig {
        floating: vec![tessera_settings::FloatingBundle {
            enabled: true,
            bundle_id: "Emacs".into(),
            window_titles: vec![pattern.clone()],
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }],
        ..AppConfig::default()
    };
    let rules = [WorkspaceRule {
        id: "Emacs".into(),
        window_titles: vec![pattern.clone()],
        destination: RuleDestination::named(WorkspaceId::new(1)),
        scope: None,
        enabled: true,
    }];
    assert!(config.set_window_workspaces(&rules));
    save_config(&path, &config).unwrap();

    let (loaded, diagnostics) = load_config(&path).unwrap();

    assert!(diagnostics.is_empty(), "{pattern:?}: {diagnostics:?}");
    assert_eq!(loaded.floating[0].window_titles, vec![pattern.clone()]);
    assert_eq!(loaded.window_workspaces(), rules);
}

fn field_diagnostics(path: &std::path::Path) -> Vec<String> {
    let (_, diagnostics) = load_config(path).unwrap();
    diagnostics
        .into_iter()
        .filter(|d| d.code == "error-config-unsupported-key")
        .filter_map(|d| d.field)
        .collect()
}

/// An unknown field on a stored row is kept on save and named on load, so a
/// typo or a newer option is never silently ignored.
#[test]
fn an_unknown_assignment_field_is_reported_and_survives_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "workspace-assignments:\n  - id: Plain\n    workspace: 0\n  - id: Browser\n    workspace: 1\n    future-option: work\n  - id: Typo\n    workspace: 2\n    workspce: 2\n  - id: Broken\n    workspace: nope\n    future-option: x\n",
    )
    .unwrap();
    assert_eq!(
        field_diagnostics(&path),
        [
            "workspace-assignments[1].future-option",
            "workspace-assignments[2].workspce"
        ]
    );
    let (config, _) = load_config(&path).unwrap();
    save_config(&path, &config).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("future-option: work"), "{saved}");
    assert!(saved.contains("workspce: 2"), "{saved}");
}

#[test]
fn an_unknown_workspace_layout_field_is_reported_and_survives_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "tessera-workspace-layouts:\n  '0': tall\n  '1':\n    layout: tall\n    future-option: a\n    outputs:\n      HDMI-1:\n        layout: column\n        future-nested: b\n    bsp-splits:\n      HDMI-1: [600]\n",
    )
    .unwrap();
    assert_eq!(
        field_diagnostics(&path),
        [
            "tessera-workspace-layouts[1].future-option",
            "tessera-workspace-layouts[1].outputs.HDMI-1.future-nested"
        ]
    );
    let (config, _) = load_config(&path).unwrap();
    save_config(&path, &config).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("future-option: a"), "{saved}");
    assert!(saved.contains("future-nested: b"), "{saved}");
}

#[test]
fn reordering_assignments_keeps_the_fields_of_each_entry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "workspace-assignments:\n  - id: first\n    workspace: 0\n    note: keep me\n  - id: second\n    workspace: 1\n",
    )
    .unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let mut rules = config.window_workspaces();
    rules.reverse();
    config.set_window_workspaces(&rules);
    save_config(&path, &config).unwrap();
    let (config, _) = load_config(&path).unwrap();
    let tessera_config::RawValue::Sequence(entries) = &config.extra[WINDOW_WORKSPACES_KEY] else {
        panic!("assignments")
    };
    let saved = std::fs::read_to_string(&path).unwrap();
    assert_eq!(config.window_workspaces(), rules);
    let moved = saved.find("id: first").expect(&saved);
    assert!(saved.find("id: second").unwrap() < moved, "{saved}");
    assert!(saved[moved..].contains("note: keep me"), "{saved}");
    assert_eq!(entries.len(), 2);
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Floating-rule undo retains original syntax without reverting intervening edits.

use std::path::Path;

use tessera_config::persistence::{SaveRequest, save_with};
use tessera_config::{AppConfig, load_config};
use tessera_settings::FloatingBundle;

fn save_over(
    path: &Path,
    config: &AppConfig,
    existing: &str,
    floating_source: Option<&str>,
) -> String {
    let request = SaveRequest::new(Some(existing), &|_| Ok(())).floating_source(floating_source);
    save_with(path, config, &request).unwrap()
}

#[test]
fn undo_reuses_rule_syntax_after_another_rule_and_an_external_edit() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let original = "floating:\n  - id: Gimp\n    window-titles: ['^Tools']\n    x-future-rule-field: {nested: [one, two]}\nx-note: before\n";
    std::fs::write(&path, original).unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let removed = config.remove_floating_rule(0).unwrap();
    let after_remove = save_over(&path, &config, original, None);
    assert!(!after_remove.contains("Gimp"));

    config.floating.push(FloatingBundle {
        bundle_id: "Calculator".into(),
        window_titles: vec![],
        enabled: true,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    });
    let after_add = save_over(&path, &config, &after_remove, None);
    let external = after_add.replace("x-note: before", "x-note: after");
    std::fs::write(&path, &external).unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    config.restore_floating_rule(removed);
    let restored = save_over(&path, &config, &external, Some(original));
    assert!(restored.contains("window-titles: ['^Tools']"), "{restored}");
    assert!(
        restored.contains("x-future-rule-field: {nested: [one, two]}"),
        "{restored}"
    );
    assert!(restored.contains("x-note: after"), "{restored}");
    let (reloaded, _) = load_config(&path).unwrap();
    assert_eq!(reloaded.floating.len(), 2);
    assert_eq!(reloaded.floating[0].bundle_id, "Gimp");
    assert_eq!(reloaded.floating[1].bundle_id, "Calculator");
}

#[test]
fn undo_restores_a_rule_from_an_aliased_floating_list() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let original = "x-rules: &rules [Gimp]\nfloating: *rules\nx-note: keep\n";
    std::fs::write(&path, original).unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let removed = config.remove_floating_rule(0).unwrap();
    let after_remove = save_over(&path, &config, original, None);
    assert!(load_config(&path).unwrap().0.floating.is_empty());

    config.restore_floating_rule(removed);
    let restored = save_over(&path, &config, &after_remove, Some(original));

    let (reloaded, _) = load_config(&path).unwrap();
    assert_eq!(reloaded.floating.len(), 1);
    assert_eq!(reloaded.floating[0].bundle_id, "Gimp");
    assert_eq!(reloaded.extra, config.extra);
    assert!(restored.contains("x-rules: &rules [Gimp]"), "{restored}");
    assert!(restored.contains("x-note: keep"), "{restored}");
}

#[test]
fn undo_keeps_unknown_fields_of_an_aliased_floating_list() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let original = "x-rules: &rules\n  - id: Gimp\n    window-titles: ['^Tools']\n    x-future-rule-field: {nested: [one, two]}\nfloating: *rules\n";
    std::fs::write(&path, original).unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let removed = config.remove_floating_rule(0).unwrap();
    let after_remove = save_over(&path, &config, original, None);
    std::fs::write(&path, &after_remove).unwrap();

    config.restore_floating_rule(removed);
    let restored = save_over(&path, &config, &after_remove, Some(original));

    // The anchor keeps its own copy; the check is on the rewritten list.
    let list = &restored[restored.find("\nfloating:").unwrap()..];
    assert!(list.contains("^Tools"), "{restored}");
    assert!(list.contains("x-future-rule-field:"), "{restored}");
    assert!(list.contains("- two"), "{restored}");
}

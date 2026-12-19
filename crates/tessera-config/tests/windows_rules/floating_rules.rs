// SPDX-License-Identifier: GPL-3.0-or-later
//! Floating-rule behaviour: how rules select and float windows when decoded from the configuration.
use std::collections::BTreeMap;
use std::fs;

use tessera_config::{RawValue, load_config, save_config};
use tessera_settings::FloatingBundle;

fn raw(path: &std::path::Path) -> BTreeMap<String, RawValue> {
    serde_saphyr::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn nested_floating_extensions_keep_shape_through_edits_and_saves() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.yml");
    let target = dir.path().join("target.yml");
    let text = "floating:\n  - id: app\n    window-titles: [Editor]\n    future: {enabled: true, items: [null, 2.5, '1']}\n  - other\n  - id: empty\n    window-titles: []\n    future: false\nfloating-is-blacklist: true\n";
    fs::write(&source, text).unwrap();
    let (loaded, _) = load_config(&source).unwrap();
    save_config(&target, &loaded).unwrap();
    assert_eq!(raw(&target)["floating"], raw(&source)["floating"]);
    let (mut config, diagnostics) = load_config(&target).unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("floating[0].future"))
    );
    config.floating[0].window_titles = vec!["Changed".into(), "Dialog".into()];
    config.floating.swap(0, 2);
    config.floating_is_blacklist = false;
    save_config(&target, &config).unwrap();
    let values = raw(&target);
    let RawValue::Sequence(entries) = &values["floating"] else {
        panic!()
    };
    let RawValue::Sequence(original) = &raw(&source)["floating"] else {
        panic!()
    };
    assert_eq!(entries[0], original[2]);
    assert_eq!(entries[1], original[1]);
    let RawValue::Mapping(edited) = &entries[2] else {
        panic!()
    };
    let RawValue::Mapping(before) = &original[0] else {
        panic!()
    };
    assert_eq!(edited["future"], before["future"]);
    assert_eq!(
        edited["window-titles"],
        RawValue::Sequence(vec![
            RawValue::String("Changed".into()),
            RawValue::String("Dialog".into())
        ])
    );
    assert_eq!(values["floating-is-blacklist"], RawValue::Bool(false));
    let (again, _) = load_config(&target).unwrap();
    save_config(&target, &again).unwrap();
    assert_eq!(raw(&target), values);
    assert_eq!(fs::read_to_string(&source).unwrap(), text);
}

const FLOATING_FILE: &str = r#"layouts:
  - tall
floating:
  - id: app-with-titles
    window-titles:
      - Title One
      - Title Two
    custom-rule-attr: 42
  - id: app-without-titles
    rule-opt: true
  - id: app-empty-titles
    window-titles: []
  - bare-app
floating-is-blacklist: false
small-window-size: 500
float-small-windows: true
unknown-root: preserve-me
"#;

fn floating_file() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source.yml");
    fs::write(&source, FLOATING_FILE).unwrap();
    (dir, source)
}

fn two_titles() -> Vec<String> {
    vec!["Title One".to_string(), "Title Two".to_string()]
}

#[test]
fn floating_rules_load_with_titles_without_titles_and_unknown_fields() {
    let (_dir, source) = floating_file();
    let (config, diagnostics) = load_config(&source).unwrap();

    assert_eq!(config.floating.len(), 4);
    assert_eq!(config.floating[0].bundle_id, "app-with-titles");
    assert_eq!(config.floating[0].window_titles, two_titles());
    assert_eq!(config.floating[1].bundle_id, "app-without-titles");
    assert!(config.floating[1].window_titles.is_empty());
    assert_eq!(config.floating[2].bundle_id, "app-empty-titles");
    assert!(config.floating[2].window_titles.is_empty());
    assert_eq!(config.floating[3].bundle_id, "bare-app");
    assert!(config.floating[3].window_titles.is_empty());
    assert!(!config.floating_is_blacklist);
    assert_eq!(config.small_window_size, 500);
    assert!(config.float_small_windows);
    assert_eq!(
        config.extra.get("unknown-root"),
        Some(&RawValue::String("preserve-me".into()))
    );

    // The unknown rule fields are reported.
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("floating[0].custom-rule-attr"))
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some("floating[1].rule-opt"))
    );
}

#[test]
fn editing_unrelated_settings_keeps_the_floating_rules_and_their_unknown_fields() {
    let (_dir, source) = floating_file();
    let (mut config, _) = load_config(&source).unwrap();
    config.window_margin_size = 16;
    config.window_margins = true;
    config.small_window_size = 420;
    save_config(&source, &config).unwrap();

    let (reloaded, _) = load_config(&source).unwrap();
    assert_eq!(reloaded.window_margin_size, 16);
    assert!(reloaded.window_margins);
    assert_eq!(reloaded.small_window_size, 420);
    assert!(!reloaded.floating_is_blacklist);
    assert_eq!(reloaded.floating.len(), 4);
    assert_eq!(reloaded.floating[0].window_titles, two_titles());
    assert_eq!(
        reloaded.extra.get("unknown-root"),
        Some(&RawValue::String("preserve-me".into()))
    );

    let values = raw(&source);
    let RawValue::Sequence(entries) = &values["floating"] else {
        panic!("expected sequence")
    };
    let RawValue::Mapping(app0) = &entries[0] else {
        panic!()
    };
    assert_eq!(app0["custom-rule-attr"], RawValue::Integer(42));
    let RawValue::Mapping(app1) = &entries[1] else {
        panic!()
    };
    assert_eq!(app1["rule-opt"], RawValue::Bool(true));
}

#[test]
fn an_explicit_removal_saves_cleanly_and_the_rule_can_be_restored() {
    let (_dir, source) = floating_file();
    let (mut config, _) = load_config(&source).unwrap();

    let removed = config.remove_floating_rule(1).expect("rule 1 should exist");
    assert_eq!(removed.bundle.bundle_id, "app-without-titles");
    assert_eq!(config.floating.len(), 3);
    save_config(&source, &config).expect("explicit removal must save cleanly");

    let (reloaded, _) = load_config(&source).unwrap();
    assert_eq!(reloaded.floating.len(), 3);
    assert!(
        reloaded
            .floating
            .iter()
            .all(|b| b.bundle_id != "app-without-titles")
    );

    config.restore_floating_rule(removed);
    assert_eq!(config.floating.len(), 4);
    save_config(&source, &config).expect("restored rule must save cleanly");
    let (restored, _) = load_config(&source).unwrap();
    assert_eq!(restored.floating.len(), 4);
    let values = raw(&source);
    let RawValue::Sequence(entries) = &values["floating"] else {
        panic!("expected sequence")
    };
    let RawValue::Mapping(app1) = &entries[1] else {
        panic!()
    };
    assert_eq!(app1["rule-opt"], RawValue::Bool(true));
}

#[test]
fn an_implicit_removal_of_a_rule_with_unknown_fields_fails_and_keeps_the_file() {
    let (_dir, source) = floating_file();
    let (mut config, _) = load_config(&source).unwrap();
    let before = fs::read_to_string(&source).unwrap();

    // `app-with-titles` carries `custom-rule-attr`: dropping it without the
    // explicit removal API would lose that field.
    config.floating.remove(0);
    assert!(save_config(&source, &config).is_err());
    assert_eq!(
        fs::read_to_string(&source).unwrap(),
        before,
        "failed save must keep disk bytes identical"
    );
}

#[test]
fn partial_edits_preserve_floating_polarity_and_unknown_rule_fields() {
    for blacklist in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("partial-edit.yml");
        let yaml = format!(
            "floating:\n  - id: editor\n    window-titles: [Main]\n    future-rule-field: {{enabled: true}}\nfloating-is-blacklist: {blacklist}\nunknown-root-field: keep-me\n"
        );
        fs::write(&path, yaml).unwrap();

        let (mut config, _) = load_config(&path).unwrap();
        config.window_margin_size = 19;
        config.floating[0].window_titles = vec!["Updated".into()];
        save_config(&path, &config).unwrap();

        let (reloaded, _) = load_config(&path).unwrap();
        assert_eq!(reloaded.floating_is_blacklist, blacklist);
        assert_eq!(reloaded.window_margin_size, 19);
        assert_eq!(reloaded.floating[0].window_titles, ["Updated"]);
        assert_eq!(
            reloaded.extra.get("unknown-root-field"),
            Some(&RawValue::String("keep-me".into()))
        );
        let encoded = raw(&path);
        let RawValue::Sequence(rules) = &encoded["floating"] else {
            panic!("expected floating rules sequence");
        };
        let RawValue::Mapping(rule) = &rules[0] else {
            panic!("expected detailed floating rule");
        };
        assert_eq!(
            rule["future-rule-field"],
            RawValue::Mapping(BTreeMap::from([("enabled".into(), RawValue::Bool(true)),]))
        );
        assert_eq!(encoded["floating-is-blacklist"], RawValue::Bool(blacklist));
    }
}

#[test]
fn duplicate_floating_templates_are_removed_and_restored_by_index() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("duplicates.yml");
    fs::write(
        &source,
        "floating:\n  - id: duplicate\n    window-titles: [Editor]\n    variant: first\n  - id: duplicate\n    window-titles: [Editor]\n    variant: second\n  - tail\n",
    )
    .unwrap();
    let (mut config, _) = load_config(&source).unwrap();

    let removed = config
        .remove_floating_rule(1)
        .expect("second duplicate should be removable by index");
    assert_eq!(removed.index, 1);
    save_config(&source, &config).unwrap();
    let after_remove = raw(&source);
    let RawValue::Sequence(entries) = &after_remove["floating"] else {
        panic!()
    };
    assert_eq!(entries.len(), 2);
    let RawValue::Mapping(second) = &entries[0] else {
        panic!()
    };
    assert_eq!(second["variant"], RawValue::String("first".into()));

    config.restore_floating_rule(removed);
    save_config(&source, &config).unwrap();
    let after_restore = raw(&source);
    let RawValue::Sequence(entries) = &after_restore["floating"] else {
        panic!()
    };
    assert_eq!(entries.len(), 3);
    for (entry, variant) in entries.iter().zip(["first", "second", "tail"]) {
        match (entry, variant) {
            (RawValue::Mapping(map), "first" | "second") => {
                assert_eq!(map["variant"], RawValue::String(variant.into()));
            }
            (RawValue::String(id), "tail") => assert_eq!(id, "tail"),
            _ => panic!("template order/identity was not preserved: {entries:?}"),
        }
    }
}

#[test]
fn floating_rule_without_template_can_be_removed_and_restored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plain.yml");
    fs::write(&path, "floating: [one, two]\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    assert!(!config.extra.contains_key("floating"));

    let removed = config.remove_floating_rule(0).unwrap();
    assert_eq!(removed.bundle.bundle_id, "one");
    save_config(&path, &config).unwrap();
    let (after_remove, _) = load_config(&path).unwrap();
    assert_eq!(
        after_remove
            .floating
            .iter()
            .map(|bundle| bundle.bundle_id.as_str())
            .collect::<Vec<_>>(),
        vec!["two"]
    );

    config.restore_floating_rule(removed);
    save_config(&path, &config).unwrap();
    let (restored, _) = load_config(&path).unwrap();
    assert_eq!(
        restored
            .floating
            .iter()
            .map(|bundle| bundle.bundle_id.as_str())
            .collect::<Vec<_>>(),
        vec!["one", "two"]
    );
}

fn rule_identifiers(config: &tessera_config::AppConfig) -> Vec<String> {
    config
        .rule_set()
        .floating_rules
        .into_iter()
        .map(|rule| rule.selector.map(|s| s.pattern).unwrap_or(rule.id))
        .collect()
}

#[test]
fn remove_and_restore_floating_rule_keep_window_rules_in_lockstep() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("lockstep.yml");
    fs::write(
        &path,
        "floating:\n  - first-app\n  - app_id: multi-app\n    bundle_id: multi-bundle\n  - app_id: other-app\n    bundle_id: other-bundle\n  - last-app\n",
    )
    .unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let before = rule_identifiers(&config);
    for id in [
        "first-app",
        "multi-app",
        "multi-bundle",
        "other-app",
        "other-bundle",
        "last-app",
    ] {
        assert!(before.iter().any(|r| r == id), "{id} missing in {before:?}");
    }

    let removed = config.remove_floating_rule(1).unwrap();
    let after_remove = rule_identifiers(&config);
    assert!(
        !after_remove
            .iter()
            .any(|r| r == "multi-app" || r == "multi-bundle")
    );
    assert!(after_remove.iter().any(|r| r == "first-app"));
    assert!(after_remove.iter().any(|r| r == "last-app"));

    config.restore_floating_rule(removed);
    assert_eq!(rule_identifiers(&config), before);

    let removed = config.remove_floating_rule(0).unwrap();
    assert!(!rule_identifiers(&config).iter().any(|r| r == "first-app"));
    config.restore_floating_rule(removed);
    assert_eq!(rule_identifiers(&config), before);

    // Index 2 sits behind a multi-rule entry, so its window_rules offset (3) differs from its index (2).
    let removed = config.remove_floating_rule(2).unwrap();
    let after_remove = rule_identifiers(&config);
    assert!(
        !after_remove
            .iter()
            .any(|r| r == "other-app" || r == "other-bundle")
    );
    for id in ["first-app", "multi-app", "multi-bundle", "last-app"] {
        assert!(
            after_remove.iter().any(|r| r == id),
            "{id} lost: {after_remove:?}"
        );
    }
    config.restore_floating_rule(removed);
    assert_eq!(rule_identifiers(&config), before);

    let removed = config.remove_floating_rule(3).unwrap();
    assert!(!rule_identifiers(&config).iter().any(|r| r == "last-app"));
    config.restore_floating_rule(removed);
    assert_eq!(rule_identifiers(&config), before);
}

#[test]
fn remove_floating_rule_after_add_reorder_and_title_edits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("template_divergence.yml");
    // File starts with a rich template entry (wm_class map) plus another entry
    fs::write(
        &path,
        "floating:\n  - id: {wm_class: rich_app}\n    window-titles: [Alpha]\n    extra_key: custom\n  - id: other_app\n",
    )
    .unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    assert!(config.extra.contains_key("floating"));

    // Case A: Add a new rule at the beginning (diverges indices between floating and extra["floating"])
    config.floating.insert(
        0,
        FloatingBundle {
            bundle_id: "new_plain_app".into(),
            window_titles: vec![],
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    );
    // Now config.floating is:
    //   0: new_plain_app (no template)
    //   1: rich_app (has template at extra["floating"][0])
    //   2: other_app (has template at extra["floating"][1])
    // Removing index 0 (new_plain_app, no template) must succeed and return Some(None)
    let removed_plain = config
        .remove_floating_rule(0)
        .expect("new plain rule should be removable even when extra['floating'] exists");
    assert_eq!(removed_plain.bundle.bundle_id, "new_plain_app");
    assert_eq!(removed_plain.template, None);

    // Case B: Reorder the rules
    // Current floating: [rich_app, other_app]
    // Let's add another rule in front:
    config.floating.insert(
        0,
        FloatingBundle {
            bundle_id: "another_plain".into(),
            window_titles: vec![],
            enabled: true,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        },
    );
    // config.floating is: 0: another_plain, 1: rich_app, 2: other_app
    // Swap 1 and 2 -> 0: another_plain, 1: other_app, 2: rich_app
    config.floating.swap(1, 2);
    // rich_app is at index 2, but its template in extra["floating"] is at index 0!
    // Removing rich_app at index 2 must succeed, finding the template at extra["floating"][0]
    let removed_rich = config
        .remove_floating_rule(2)
        .expect("rich rule should be removable after reordering diverged indices");
    assert_eq!(removed_rich.bundle.bundle_id, "rich_app");
    assert!(
        removed_rich.template.is_some(),
        "removed rich rule must keep its template"
    );
    save_config(&path, &config).expect("config must save cleanly after removing rich rule");

    // Case C: Edit titles of a rule with a template then remove it
    // Reload fresh config with template
    fs::write(
        &path,
        "floating:\n  - id: {wm_class: edit_app}\n    window-titles: [Before]\n    extra_key: custom\n",
    )
    .unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    // User edits titles via SetFloatingRuleTitles
    config.floating[0].window_titles = vec!["After".into()];
    // In extra["floating"], template still has window-titles: [Before].
    // Removing this rule must succeed (finding template by bundle_id)
    let removed = config
        .remove_floating_rule(0)
        .expect("rule with edited titles should still be removable");
    assert_eq!(removed.bundle.bundle_id, "edit_app");
    assert!(removed.template.is_some());
    save_config(&path, &config).expect("save must succeed without unmatched template error");
}

#[test]
fn rule_set_follows_titles_and_entries_in_lockstep() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sync_lockstep.yml");
    fs::write(
        &path,
        "floating:
  - id: app-with-titles
    window-titles:
      - TitleA
      - TitleB
  - app-no-titles
",
    )
    .unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    config.floating_is_blacklist = false;
    let rules_before = config.rule_set().floating_rules;
    assert_eq!(rules_before[0].window_titles, vec!["TitleA", "TitleB"]);
    assert_eq!(rules_before[1].id, "app-no-titles");

    // Mutate titles on bundle 0
    config.floating[0].window_titles = vec!["OnlyTitle".to_string()];
    let rules_after = config.rule_set().floating_rules;
    assert_eq!(rules_after[0].window_titles, vec!["OnlyTitle"]);

    // Append a new bundle
    config.floating.push(tessera_settings::FloatingBundle {
        enabled: true,
        bundle_id: "brand-new".to_string(),
        window_titles: Vec::new(),
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    });
    let rules_after_add = config.rule_set().floating_rules;
    assert_eq!(rules_after_add.len(), 3);
    assert_eq!(rules_after_add[2].id, "brand-new");
}

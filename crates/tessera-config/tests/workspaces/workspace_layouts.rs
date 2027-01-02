// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_config::{
    AppConfig, MalformedExtension, RawValue, WORKSPACE_LAYOUTS_KEY, WorkspaceLayoutEntry,
    load_config, save_config,
};
use tessera_core::layout::LayoutId;

#[test]
fn workspace_layouts_round_trip_and_preserve_unknown_keys() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "mystery: {future: 7}\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    assert!(config.set_workspace_layout(2, LayoutId::Wide).unwrap());
    assert!(!config.set_workspace_layout(2, LayoutId::Wide).unwrap());
    save_config(&path, &config).unwrap();
    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(loaded.workspace_layouts().get(&2), Some(&LayoutId::Wide));
    assert!(
        diagnostics
            .iter()
            .all(|d| d.field.as_deref() != Some(WORKSPACE_LAYOUTS_KEY))
    );
    assert!(std::fs::read_to_string(path).unwrap().contains("mystery"));
}

#[test]
fn a_malformed_mapping_is_kept_and_left_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tessera-workspace-layouts: malformed\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    assert!(config.workspace_layouts().is_empty());
    assert_eq!(
        config.set_workspace_layout(1, LayoutId::Column),
        Err(MalformedExtension {
            key: WORKSPACE_LAYOUTS_KEY
        })
    );
    assert!(config.workspace_layouts().is_empty());
    save_config(&path, &config).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("tessera-workspace-layouts: malformed"),
        "{text}"
    );
}

#[test]
fn reloading_the_saved_file_produces_no_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let mut config = AppConfig::default();
    config.set_workspace_layout(1, LayoutId::Wide).unwrap();
    save_config(&path, &config).unwrap();
    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(loaded.workspace_layouts().get(&1), Some(&LayoutId::Wide));
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn the_plain_layout_id_form_still_loads_and_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    // The form Tessera wrote before options existed: plain layout ids, quoted index keys.
    std::fs::write(
        &path,
        "tessera-workspace-layouts:\n  \"1\": tall\n  \"2\": wide\n",
    )
    .unwrap();
    let (mut config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(config.workspace_layouts().get(&1), Some(&LayoutId::Tall));
    assert_eq!(config.workspace_layouts().get(&2), Some(&LayoutId::Wide));
    let entry = &config.workspace_layout_entries()[&1];
    assert_eq!(
        *entry,
        WorkspaceLayoutEntry {
            layout: LayoutId::Tall,
            main_pane_ratio: None,
            main_pane_count: None,
            custom: None,
        }
    );
    // Saving untouched entries keeps the plain form.
    assert!(!config.set_workspace_layout(1, LayoutId::Tall).unwrap());
    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(reloaded.workspace_layouts(), config.workspace_layouts());
    assert!(matches!(
        reloaded.extra.get(WORKSPACE_LAYOUTS_KEY),
        Some(RawValue::Mapping(entries)) if entries.values().all(|v| matches!(v, RawValue::String(_)))
    ));
}

#[test]
fn layout_options_round_trip_in_the_mapping_form() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "mystery: {future: 7}\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let tuned = WorkspaceLayoutEntry {
        layout: LayoutId::Wide,
        main_pane_ratio: Some(0.65),
        main_pane_count: Some(3),
        custom: None,
    };
    assert!(config.set_workspace_layout_entry(4, tuned.clone()).unwrap());
    assert!(!config.set_workspace_layout_entry(4, tuned.clone()).unwrap());
    // Default options collapse to the plain layout id.
    assert!(
        config
            .set_workspace_layout_entry(
                5,
                WorkspaceLayoutEntry {
                    layout: LayoutId::Column,
                    main_pane_ratio: Some(0.5),
                    main_pane_count: Some(1),
                    custom: None,
                }
            )
            .unwrap()
    );
    save_config(&path, &config).unwrap();
    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert!(
        diagnostics
            .iter()
            .all(|d| d.field.as_deref() != Some(WORKSPACE_LAYOUTS_KEY)),
        "{diagnostics:?}"
    );
    let entries = loaded.workspace_layout_entries();
    assert_eq!(entries[&4], tuned);
    assert_eq!(entries[&5].layout, LayoutId::Column);
    assert_eq!(entries[&5].main_pane_ratio, None);
    assert_eq!(entries[&5].main_pane_count, None);
    assert_eq!(loaded.workspace_layouts().get(&4), Some(&LayoutId::Wide));
    assert!(std::fs::read_to_string(path).unwrap().contains("mystery"));
}

/// An edit must store the pane count the way a reload reads it back, so the
/// session's copy equals the saved file's and an unchanged re-save is a no-op.
#[test]
fn an_edited_layout_entry_equals_the_config_reloaded_from_the_saved_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let mut config = AppConfig::default();
    let tuned = WorkspaceLayoutEntry {
        layout: LayoutId::Wide,
        main_pane_ratio: Some(0.65),
        main_pane_count: Some(3),
        custom: None,
    };
    assert!(config.set_workspace_layout_entry(4, tuned.clone()).unwrap());
    save_config(&path, &config).unwrap();

    let (mut loaded, _) = load_config(&path).unwrap();

    assert_eq!(loaded, config);
    assert!(!loaded.set_workspace_layout_entry(4, tuned).unwrap());
}

#[test]
fn changing_only_the_layout_keeps_the_stored_options() {
    let mut config = AppConfig::default();
    config
        .set_workspace_layout_entry(
            1,
            WorkspaceLayoutEntry {
                layout: LayoutId::Tall,
                main_pane_ratio: Some(0.7),
                main_pane_count: Some(2),
                custom: None,
            },
        )
        .unwrap();
    assert!(config.set_workspace_layout(1, LayoutId::Wide).unwrap());
    assert_eq!(
        config.workspace_layout_entries()[&1],
        WorkspaceLayoutEntry {
            layout: LayoutId::Wide,
            main_pane_ratio: Some(0.7),
            main_pane_count: Some(2),
            custom: None,
        }
    );
}

#[test]
fn out_of_range_options_are_reported_and_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "tessera-workspace-layouts:\n  \"1\": {layout: tall, main-pane-ratio: 7.0, main-pane-count: 0}\n",
    )
    .unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    let entry = &config.workspace_layout_entries()[&1];
    assert_eq!(entry.layout, LayoutId::Tall);
    assert_eq!(entry.main_pane_ratio, None);
    assert_eq!(entry.main_pane_count, None);
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some(WORKSPACE_LAYOUTS_KEY)),
        "{diagnostics:?}"
    );
}

const MIXED_FORMS: &str = "tessera-workspace-layouts:
  \"0\": tall
  \"1\": {layout: wide, main-pane-ratio: 0.6, future: 1}
  \"2\":
    layout: tall
    outputs:
      HDMI-1: column
      DP-1: {layout: wide, main-pane-ratio: 0.7, main-pane-count: 2, glow: on}
";

/// The fields of `MIXED_FORMS` this build does not read: named, never dropped.
const MIXED_FORMS_UNSUPPORTED: [&str; 2] = [
    "tessera-workspace-layouts[1].future",
    "tessera-workspace-layouts[2].outputs.DP-1.glow",
];

fn unsupported_fields(diagnostics: &[tessera_config::ConfigDiagnostic]) -> Vec<&str> {
    diagnostics
        .iter()
        .inspect(|d| assert_eq!(d.code, "error-config-unsupported-key", "{d:?}"))
        .filter_map(|d| d.field.as_deref())
        .collect()
}

#[test]
fn per_output_entries_round_trip_next_to_both_older_forms() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, MIXED_FORMS).unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert_eq!(unsupported_fields(&diagnostics), MIXED_FORMS_UNSUPPORTED);

    let entries = config.workspace_layout_entries();
    assert_eq!(entries[&0].layout, LayoutId::Tall);
    assert_eq!(entries[&1].layout, LayoutId::Wide);
    assert_eq!(entries[&1].main_pane_ratio, Some(0.6));
    assert_eq!(entries[&2].layout, LayoutId::Tall);
    assert!(config.workspace_output_layout_entries(0).is_empty());
    assert!(config.workspace_output_layout_entries(1).is_empty());
    let outputs = config.workspace_output_layout_entries(2);
    assert_eq!(outputs.len(), 2);
    assert_eq!(
        outputs["HDMI-1"],
        WorkspaceLayoutEntry {
            layout: LayoutId::Column,
            main_pane_ratio: None,
            main_pane_count: None,
            custom: None,
        }
    );
    assert_eq!(
        outputs["DP-1"],
        WorkspaceLayoutEntry {
            layout: LayoutId::Wide,
            main_pane_ratio: Some(0.7),
            main_pane_count: Some(2),
            custom: None,
        }
    );

    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(unsupported_fields(&diagnostics), MIXED_FORMS_UNSUPPORTED);
    assert_eq!(reloaded.workspace_layout_entries(), entries);
    assert_eq!(reloaded.workspace_output_layout_entries(2), outputs);
    let Some(RawValue::Mapping(stored)) = reloaded.extra.get(WORKSPACE_LAYOUTS_KEY) else {
        panic!("the workspace layouts stay a mapping");
    };
    assert_eq!(stored["0"], RawValue::String("tall".into()));
    let RawValue::Mapping(one) = &stored["1"] else {
        panic!("workspace 1 keeps the mapping form");
    };
    assert!(one.contains_key("future"), "{one:?}");
    let RawValue::Mapping(two) = &stored["2"] else {
        panic!("workspace 2 keeps the mapping form");
    };
    let Some(RawValue::Mapping(stored_outputs)) = two.get("outputs") else {
        panic!("workspace 2 keeps its outputs: {two:?}");
    };
    let RawValue::Mapping(dp) = &stored_outputs["DP-1"] else {
        panic!("DP-1 keeps the mapping form");
    };
    assert!(dp.contains_key("glow"), "{dp:?}");
}

#[test]
fn recording_an_output_layout_keeps_the_workspace_and_other_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, MIXED_FORMS).unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let tuned = WorkspaceLayoutEntry {
        layout: LayoutId::Column,
        main_pane_ratio: Some(0.65),
        main_pane_count: Some(3),
        custom: None,
    };

    // The plain form grows into a mapping that still names the layout.
    assert!(
        config
            .set_workspace_output_layout_entry(0, "HDMI-1", tuned.clone())
            .unwrap()
    );
    assert!(
        !config
            .set_workspace_output_layout_entry(0, "HDMI-1", tuned.clone())
            .unwrap()
    );
    assert_eq!(config.workspace_layout_entries()[&0].layout, LayoutId::Tall);
    // Another output of a workspace that already has outputs is added beside them.
    assert!(
        config
            .set_workspace_output_layout_entry(2, "eDP-1", tuned.clone())
            .unwrap()
    );
    // Rewriting the workspace's own layout keeps its outputs.
    assert!(config.set_workspace_layout(2, LayoutId::Wide).unwrap());
    // A workspace without an entry has no layout to hang outputs on.
    assert!(
        !config
            .set_workspace_output_layout_entry(7, "HDMI-1", tuned.clone())
            .unwrap()
    );
    assert!(!config.workspace_layout_entries().contains_key(&7));
    assert!(config.workspace_output_layout_entries(7).is_empty());

    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(unsupported_fields(&diagnostics), MIXED_FORMS_UNSUPPORTED);
    assert_eq!(
        reloaded.workspace_layout_entries()[&0].layout,
        LayoutId::Tall
    );
    assert_eq!(reloaded.workspace_output_layout_entries(0)["HDMI-1"], tuned);
    assert_eq!(
        reloaded.workspace_layout_entries()[&2].layout,
        LayoutId::Wide
    );
    let outputs = reloaded.workspace_output_layout_entries(2);
    assert_eq!(outputs.len(), 3);
    assert_eq!(outputs["eDP-1"], tuned);
    assert_eq!(outputs["HDMI-1"].layout, LayoutId::Column);
    assert_eq!(outputs["DP-1"].main_pane_ratio, Some(0.7));
}

#[test]
fn malformed_output_entries_are_reported_and_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "tessera-workspace-layouts:\n  \"1\":\n    layout: tall\n    outputs:\n      HDMI-1: mystery\n      DP-1: wide\n",
    )
    .unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some(WORKSPACE_LAYOUTS_KEY)),
        "{diagnostics:?}"
    );
    let outputs = config.workspace_output_layout_entries(1);
    assert_eq!(outputs.len(), 1, "{outputs:?}");
    assert_eq!(outputs["DP-1"].layout, LayoutId::Wide);

    std::fs::write(
        &path,
        "tessera-workspace-layouts:\n  \"1\": {layout: tall, outputs: wide}\n",
    )
    .unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some(WORKSPACE_LAYOUTS_KEY)),
        "{diagnostics:?}"
    );
    assert_eq!(config.workspace_layout_entries()[&1].layout, LayoutId::Tall);
    assert!(config.workspace_output_layout_entries(1).is_empty());
}

/// Loads `text`, runs `setter`, saves, and reloads: the setter's result, the
/// load diagnostics, and the stored workspace layouts before and after.
fn through_setter(
    text: &str,
    setter: impl FnOnce(&mut AppConfig) -> Result<bool, MalformedExtension>,
) -> (
    Result<bool, MalformedExtension>,
    Vec<tessera_config::ConfigDiagnostic>,
    Option<RawValue>,
    Option<RawValue>,
) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, text).unwrap();
    let (mut config, diagnostics) = load_config(&path).unwrap();
    let before = config.extra.get(WORKSPACE_LAYOUTS_KEY).cloned();
    let changed = setter(&mut config);
    save_config(&path, &config).unwrap();
    let (reloaded, _) = load_config(&path).unwrap();
    (
        changed,
        diagnostics,
        before,
        reloaded.extra.get(WORKSPACE_LAYOUTS_KEY).cloned(),
    )
}

#[test]
fn a_malformed_outputs_field_is_reported_kept_and_not_replaced() {
    let tuned = WorkspaceLayoutEntry {
        layout: LayoutId::Wide,
        main_pane_ratio: None,
        main_pane_count: None,
        custom: None,
    };
    for malformed in ["wide", "[wide, tall]", "7"] {
        let text = format!(
            "tessera-workspace-layouts:\n  \"1\":\n    layout: tall\n    outputs: {malformed}\n"
        );
        let (changed, diagnostics, before, after) = through_setter(&text, |config| {
            config.set_workspace_output_layout_entry(1, "HDMI-1", tuned.clone())
        });
        assert!(
            diagnostics
                .iter()
                .any(|d| d.field.as_deref() == Some(WORKSPACE_LAYOUTS_KEY)),
            "{diagnostics:?}"
        );
        assert_eq!(
            changed,
            Err(WORKSPACE_MALFORMED),
            "`outputs: {malformed}` must be reported and left alone"
        );
        assert!(before.is_some());
        assert_eq!(after, before, "`outputs: {malformed}` was replaced");
    }
}

#[test]
fn a_malformed_bsp_splits_field_is_reported_kept_and_not_replaced() {
    for malformed in ["[620, 380]", "grid", "7"] {
        let text = format!(
            "tessera-workspace-layouts:\n  \"1\":\n    layout: bsp\n    bsp-splits: {malformed}\n"
        );
        let (changed, diagnostics, before, after) = through_setter(&text, |config| {
            config.set_bsp_splits(1, "HDMI-1", &[], &[700])
        });
        assert!(
            diagnostics
                .iter()
                .any(|d| d.field.as_deref() == Some(WORKSPACE_LAYOUTS_KEY)),
            "{diagnostics:?}"
        );
        assert_eq!(
            changed,
            Err(WORKSPACE_MALFORMED),
            "`bsp-splits: {malformed}` must be reported and left alone"
        );
        assert!(before.is_some());
        assert_eq!(after, before, "`bsp-splits: {malformed}` was replaced");
    }
}

/// A `bsp-splits` field that is not a mapping is malformed whether splits are
/// stored or forgotten.
#[test]
fn a_malformed_bsp_splits_field_is_reported_when_forgetting_too() {
    let text = "tessera-workspace-layouts:\n  \"1\":\n    layout: bsp\n    bsp-splits: grid\n";
    let (changed, _, before, after) = through_setter(text, |config| {
        config.set_bsp_splits(1, "HDMI-1", &[], &[500])
    });
    assert_eq!(changed, Err(WORKSPACE_MALFORMED));
    assert_eq!(after, before);
}

/// A workspace entry the setters cannot read, or a top-level value that is not
/// a mapping, is reported by every setter that writes into it and stays in the
/// file untouched.
#[test]
fn a_malformed_workspace_value_is_reported_by_every_setter_and_kept() {
    let tuned = WorkspaceLayoutEntry {
        layout: LayoutId::Wide,
        main_pane_ratio: None,
        main_pane_count: None,
        custom: None,
    };
    for text in [
        "tessera-workspace-layouts: wide\n",
        "tessera-workspace-layouts:\n  \"1\": [wide]\n",
    ] {
        let (changed, _, before, after) = through_setter(text, |config| {
            config.set_workspace_output_layout_entry(1, "HDMI-1", tuned.clone())
        });
        assert_eq!(changed, Err(WORKSPACE_MALFORMED), "{text}");
        assert_eq!(after, before, "{text}");
        for ratios in [&[700][..], &[500][..]] {
            let (changed, _, before, after) = through_setter(text, |config| {
                config.set_bsp_splits(1, "HDMI-1", &[], ratios)
            });
            assert_eq!(changed, Err(WORKSPACE_MALFORMED), "{text} {ratios:?}");
            assert_eq!(after, before, "{text} {ratios:?}");
        }
    }
    let (changed, _, before, after) =
        through_setter("tessera-workspace-layouts: wide\n", |config| {
            config.set_workspace_layout_entry(1, tuned)
        });
    assert_eq!(changed, Err(WORKSPACE_MALFORMED));
    assert_eq!(after, before);
}

/// A key that is simply absent is not malformed: the setters report no change.
#[test]
fn an_absent_workspace_value_is_no_change_not_an_error() {
    let mut config = AppConfig::default();
    assert_eq!(config.set_bsp_splits(1, "HDMI-1", &[], &[700]), Ok(false));
    assert_eq!(
        config.set_workspace_output_layout_entry(
            1,
            "HDMI-1",
            WorkspaceLayoutEntry {
                layout: LayoutId::Wide,
                main_pane_ratio: None,
                main_pane_count: None,
                custom: None,
            }
        ),
        Ok(false)
    );
}

const WORKSPACE_MALFORMED: MalformedExtension = MalformedExtension {
    key: WORKSPACE_LAYOUTS_KEY,
};

#[test]
fn the_setters_refuse_an_unreadable_workspace_and_keep_it_byte_for_byte() {
    let replacement = WorkspaceLayoutEntry {
        layout: LayoutId::Wide,
        main_pane_ratio: None,
        main_pane_count: None,
        custom: None,
    };
    for (stored, expected) in [
        (
            "[wide]",
            RawValue::Sequence(vec![RawValue::String("wide".into())]),
        ),
        ("future-layout", RawValue::String("future-layout".into())),
        (
            "{layout: tall, main-pane-ratio: 7.0}",
            RawValue::Mapping(std::collections::BTreeMap::from([
                ("layout".into(), RawValue::String("tall".into())),
                ("main-pane-ratio".into(), RawValue::Float(7.0)),
            ])),
        ),
        (
            "{layout: tall, main-pane-count: bogus}",
            RawValue::Mapping(std::collections::BTreeMap::from([
                ("layout".into(), RawValue::String("tall".into())),
                ("main-pane-count".into(), RawValue::String("bogus".into())),
            ])),
        ),
        (
            "{layout: future-layout, future: keep}",
            RawValue::Mapping(std::collections::BTreeMap::from([
                ("layout".into(), RawValue::String("future-layout".into())),
                ("future".into(), RawValue::String("keep".into())),
            ])),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(
            &path,
            format!("tessera-workspace-layouts:\n  \"1\": {stored}\n"),
        )
        .unwrap();
        let (mut config, _) = load_config(&path).unwrap();
        assert_eq!(
            config.set_workspace_layout_entry(1, replacement.clone()),
            Err(WORKSPACE_MALFORMED),
            "{stored}"
        );
        assert_eq!(
            config.set_workspace_layout(1, LayoutId::Wide),
            Err(WORKSPACE_MALFORMED),
            "{stored}"
        );
        // A neighbouring workspace is still edited normally.
        assert!(
            config
                .set_workspace_layout_entry(2, replacement.clone())
                .unwrap()
        );
        save_config(&path, &config).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(&format!("\"1\": {stored}")), "{text}");
        let (reloaded, _) = load_config(&path).unwrap();
        let RawValue::Mapping(entries) = &reloaded.extra[WORKSPACE_LAYOUTS_KEY] else {
            panic!("workspace layouts must remain a mapping");
        };
        assert_eq!(entries["1"], expected);
        assert_eq!(reloaded.workspace_layout_entries()[&2], replacement);
    }
}

#[test]
fn the_setters_refuse_an_unreadable_workspace_output_and_keep_it_byte_for_byte() {
    let replacement = WorkspaceLayoutEntry {
        layout: LayoutId::Column,
        main_pane_ratio: None,
        main_pane_count: None,
        custom: None,
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "tessera-workspace-layouts:\n  \"1\":\n    layout: tall\n    outputs:\n      B: [wide]\n",
    )
    .unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    assert_eq!(
        config.set_workspace_output_layout_entry(1, "B", replacement.clone()),
        Err(WORKSPACE_MALFORMED)
    );
    // A neighbouring output is still edited normally.
    assert!(
        config
            .set_workspace_output_layout_entry(1, "A", replacement.clone())
            .unwrap()
    );
    save_config(&path, &config).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("B: [wide]"), "{text}");
    let (reloaded, _) = load_config(&path).unwrap();
    assert_eq!(
        reloaded.workspace_output_layout_entries(1)["A"],
        replacement
    );
    assert!(
        !reloaded
            .workspace_output_layout_entries(1)
            .contains_key("B")
    );
}

#[test]
fn retired_layouts_remembered_per_workspace_read_as_maximized() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "tessera-workspace-layouts:\n  \"1\": fullscreen\n  \"2\":\n    layout: fullscreen\n    main-pane-count: 2\n    outputs:\n      DP-1: fullscreen\n      DP-2:\n        layout: fullscreen\n",
    )
    .unwrap();
    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(diagnostics, Vec::new());
    assert_eq!(
        loaded.workspace_layouts().get(&1),
        Some(&LayoutId::Maximized)
    );
    assert_eq!(
        loaded
            .workspace_layout_entries()
            .get(&2)
            .map(|entry| entry.layout),
        Some(LayoutId::Maximized)
    );
    let outputs = loaded.workspace_output_layout_entries(2);
    assert_eq!(
        outputs.get("DP-1").map(|entry| entry.layout),
        Some(LayoutId::Maximized)
    );
    assert_eq!(
        outputs.get("DP-2").map(|entry| entry.layout),
        Some(LayoutId::Maximized)
    );
}

#[test]
fn a_custom_layout_is_stored_beside_the_layout_and_a_file_without_it_reads_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "tessera-workspace-layouts:\n  \"0\": tall\n  \"1\": {layout: wide, custom-layout: spiral}\n  \"2\": {layout: wide, custom-layout: [spiral]}\n",
    )
    .unwrap();
    let (mut config, diagnostics) = load_config(&path).unwrap();
    assert_eq!(
        diagnostics.len(),
        1,
        "only entry 2 is refused: {diagnostics:?}"
    );
    let entries = config.workspace_layout_entries();
    assert_eq!(entries[&0], WorkspaceLayoutEntry::plain(LayoutId::Tall));
    let spiral = WorkspaceLayoutEntry {
        custom: Some("spiral".into()),
        ..WorkspaceLayoutEntry::plain(LayoutId::Wide)
    };
    assert_eq!(entries[&1], spiral);

    config
        .set_workspace_layout_entry(0, spiral.clone())
        .unwrap();
    config
        .set_workspace_layout_entry(1, WorkspaceLayoutEntry::plain(LayoutId::Wide))
        .unwrap();
    save_config(&path, &config).unwrap();
    let (saved, _) = load_config(&path).unwrap();
    assert_eq!(saved.workspace_layout_entries()[&0], spiral);
    assert_eq!(
        saved.workspace_layout_entries()[&1],
        WorkspaceLayoutEntry::plain(LayoutId::Wide)
    );
}

#[test]
fn entries_follow_their_workspace_and_a_removed_one_leaves_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tessera-workspace-layouts:\n  \"0\": tall\n  \"1\": wide\n  \"2\": column\n  \"9\": grid\ntessera-output-layouts:\n  \"*\":\n    layout: bsp\n    bsp-splits:\n      0/A: [600]\n      1/A: [700]\n      2/A: [800]\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    assert!(config.renumber_workspaces(&std::collections::BTreeMap::from([(2, 1)]), 0));
    let layouts: Vec<_> = config
        .workspace_layouts()
        .into_iter()
        .map(|(workspace, layout)| (workspace, layout.key()))
        .collect();
    assert_eq!(layouts, [(0, "tall"), (1, "column"), (9, "grid")]);
    assert_eq!(
        config.every_output_splits(),
        [
            (0, "A".to_owned(), vec![600]),
            (1, "A".to_owned(), vec![800])
        ]
    );
    assert!(!config.renumber_workspaces(&std::collections::BTreeMap::new(), 0));
}

/// B shows the same windows on every workspace, so what it holds stays with the first number.
#[test]
fn an_output_on_every_workspace_keeps_what_the_first_one_held() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tessera-workspace-layouts:\n  \"0\":\n    layout: tall\n    outputs: { A: grid, B: column }\n    bsp-splits: { \"A\": [600], \"B\": [610], \"B:column\": [300, 700], \"BB\": [620] }\n    bsp-flipped: { \"B\": [true] }\n  \"1\": wide\n  \"2\":\n    layout: bsp\n    outputs: { B: tall }\ntessera-output-layouts:\n  \"*\":\n    layout: bsp\n    bsp-splits:\n      0/A: [600]\n      0/B: [610]\n      1/A: [700]\n      1/B: [710]\n      2/B: [810]\n").unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let moved = std::collections::BTreeMap::from([(1, 0), (2, 1)]);
    assert!(config.remember_spanning_outputs(&[("B", true)].into()));
    assert!(config.renumber_workspaces(&moved, 0));

    let layouts = config.workspace_layouts();
    assert_eq!(layouts, [(0, LayoutId::Wide), (1, LayoutId::Bsp)].into());
    let of = |workspace| config.workspace_output_layout_entries(workspace);
    let plain = |layout| [("B".to_owned(), WorkspaceLayoutEntry::plain(layout))].into();
    assert_eq!(of(0), plain(LayoutId::Column));
    assert_eq!(of(1), plain(LayoutId::Tall));
    let splits = config.bsp_splits(0).into_iter().collect::<Vec<_>>();
    assert_eq!(
        splits,
        [
            ("B".to_owned(), vec![610]),
            ("B:column".to_owned(), vec![300, 700])
        ]
    );
    assert_eq!(config.bsp_flips(0), [("B".to_owned(), vec![true])].into());
    assert_eq!(
        config.every_output_splits(),
        [
            (0, "A".to_owned(), vec![700]),
            (0, "B".to_owned(), vec![610]),
            (1, "B".to_owned(), vec![810])
        ]
    );
}

/// The workspace that is the first one now has nothing stored: it gets the layout it shows anyway,
/// and only when the file holds something for B.
#[test]
fn an_output_on_every_workspace_keeps_its_layout_when_the_new_first_one_has_no_entry() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let renumbered = |outputs: &str| {
        let entry = format!("  \"0\": {{ layout: tall, outputs: {{ {outputs} }} }}\n");
        let yaml = format!("layouts: [wide, tall]\ntessera-workspace-layouts:\n{entry}");
        std::fs::write(&path, yaml).unwrap();
        let (mut config, _) = load_config(&path).unwrap();
        assert!(config.remember_spanning_outputs(&[("B", true)].into()));
        assert!(config.renumber_workspaces(&[(1, 0)].into(), 0));
        config
    };

    let config = renumbered("A: grid, B: column");
    assert_eq!(config.workspace_layouts(), [(0, LayoutId::Wide)].into());
    assert_eq!(
        config.workspace_output_layout_entries(0),
        [(
            "B".to_owned(),
            WorkspaceLayoutEntry::plain(LayoutId::Column)
        )]
        .into()
    );
    assert!(renumbered("A: grid").workspace_layouts().is_empty());
}

/// An output that is not connected keeps what was last seen, also in the file.
#[test]
fn the_outputs_on_every_workspace_are_remembered_until_they_are_seen_otherwise() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let key = tessera_config::SPANNING_OUTPUTS_KEY;
    std::fs::write(&path, format!("{key}: [A, B]\n")).unwrap();
    let (mut config, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(!config.remember_spanning_outputs(&[("B", true)].into()));
    assert!(config.remember_spanning_outputs(&[("B", false), ("C", true)].into()));
    save_config(&path, &config).unwrap();
    let (mut config, _) = load_config(&path).unwrap();
    let listed = |outputs: &[&str]| {
        let outputs = outputs.iter().map(|output| (*output).to_owned());
        RawValue::Sequence(outputs.map(RawValue::String).collect())
    };
    assert_eq!(config.extra[key], listed(&["A", "C"]));

    let own = RawValue::String("mine".to_owned());
    config.extra.insert(key.to_owned(), own.clone());
    assert!(!config.remember_spanning_outputs(&[("B", true)].into()));
    assert_eq!(config.extra[key], own);
}

#[test]
fn the_oldest_absent_desktop_goes_over_the_limit_and_takes_its_layouts_along() {
    let mut config = AppConfig::default();
    let limit = u32::try_from(tessera_config::MAX_DESKTOPS).unwrap();
    let desktop = |number: u32| (format!("desktop-{number}"), number);
    for number in 1..=limit {
        config.set_workspace_layout(number, LayoutId::Wide).unwrap();
        assert!(config.remember_desktops(&[desktop(number)].into()));
    }
    // Desktop 1 is in use, so desktop 2 is the oldest that can go.
    assert!(config.remember_desktops(&[desktop(1), desktop(limit + 1)].into()));
    let known: Vec<u32> = config.desktop_numbers().into_values().collect();
    assert_eq!(known.len(), tessera_config::MAX_DESKTOPS);
    assert!(known.contains(&1) && !known.contains(&2) && known.contains(&(limit + 1)));
    let layouts = config.workspace_layouts();
    assert!(layouts.contains_key(&1) && !layouts.contains_key(&2) && layouts.contains_key(&3));
    assert!(
        !config.remember_desktops(&[desktop(1)].into()),
        "nothing new"
    );
}

/// The identifiers name desktops of this computer only.
#[test]
fn the_desktops_of_a_computer_never_reach_the_shared_folder() {
    let path = std::path::Path::new("tessera.yml");
    let mut config = AppConfig::default();
    config.remember_desktops(&[("desktop-a".to_owned(), 1)].into());
    config.set_workspace_layout(1, LayoutId::Wide).unwrap();
    config.remember_spanning_outputs(&[("A", true)].into());
    let shared = tessera_config::sync::shared_keys(path, &config).unwrap();
    for key in [
        tessera_config::DESKTOPS_KEY,
        tessera_config::SPANNING_OUTPUTS_KEY,
        WORKSPACE_LAYOUTS_KEY,
    ] {
        assert!(!shared.contains_key(key), "{key}");
    }
    let sent = "tessera-desktops: {desktop-b: 1}\ntessera-workspace-layouts: {\"1\": tall}\n";
    let read = tessera_config::sync::decode_shared(sent, path).unwrap();
    assert!(read.is_empty(), "{read:?}");
    let changes = [(tessera_config::DESKTOPS_KEY.to_owned(), None)].into();
    let applied = tessera_config::sync::apply_shared(path, &config, &changes).unwrap();
    assert_eq!(applied.desktop_numbers(), config.desktop_numbers());
}

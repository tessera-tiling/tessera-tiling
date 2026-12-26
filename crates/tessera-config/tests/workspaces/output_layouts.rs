// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-output layout storage: `tessera-output-layouts` round-trips and never
//! damages entries it does not understand.

use tessera_config::{
    AppConfig, MalformedExtension, OUTPUT_LAYOUTS_KEY, WorkspaceLayoutEntry, load_config,
    save_config,
};
use tessera_core::layout::LayoutId;

#[test]
fn output_layouts_round_trip_without_diagnostics() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let mut config = AppConfig::default();
    assert!(
        config
            .set_output_layout("HDMI-1", LayoutId::Wide, None)
            .unwrap()
    );
    assert!(
        !config
            .set_output_layout("HDMI-1", LayoutId::Wide, None)
            .unwrap(),
        "unchanged"
    );
    save_config(&path, &config).unwrap();

    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(loaded.output_layouts().get("HDMI-1"), Some(&LayoutId::Wide));
    assert!(
        diagnostics
            .iter()
            .all(|d| d.field.as_deref() != Some(OUTPUT_LAYOUTS_KEY))
    );
}

#[test]
fn unknown_entries_and_keys_survive_an_update() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "mystery: {a: 1}\ntessera-output-layouts:\n  DP-9: from-the-future\n",
    )
    .unwrap();

    let (mut config, _) = load_config(&path).unwrap();
    assert!(config.output_layouts().is_empty(), "unknown layout skipped");
    config
        .set_output_layout("DP-1", LayoutId::Column, None)
        .unwrap();
    save_config(&path, &config).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("mystery") && text.contains("from-the-future"),
        "{text}"
    );
    let (reloaded, _) = load_config(&path).unwrap();
    assert_eq!(
        reloaded.output_layouts().get("DP-1"),
        Some(&LayoutId::Column)
    );
}

#[test]
fn malformed_output_layouts_survive_an_update_and_are_reported() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tessera-output-layouts: column\n").unwrap();

    let (mut config, diagnostics) = load_config(&path).unwrap();
    assert!(
        diagnostics.iter().any(|d| {
            d.code == "error-config-invalid-output-layout"
                && d.field.as_deref() == Some(OUTPUT_LAYOUTS_KEY)
        }),
        "{diagnostics:?}"
    );
    assert_eq!(
        config.set_output_layout("DP-1", LayoutId::Column, None),
        Err(MalformedExtension {
            key: OUTPUT_LAYOUTS_KEY
        }),
        "a malformed value is reported and left alone"
    );
    save_config(&path, &config).unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("tessera-output-layouts: column"), "{text}");
}

#[test]
fn a_malformed_entry_of_another_output_survives_an_update() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tessera-output-layouts:\n  HDMI-1: [column]\n").unwrap();

    let (mut config, _) = load_config(&path).unwrap();
    assert!(
        config
            .set_output_layout("DP-1", LayoutId::Column, None)
            .unwrap()
    );
    save_config(&path, &config).unwrap();

    let (reloaded, _) = load_config(&path).unwrap();
    assert_eq!(reloaded.output_layouts()["DP-1"], LayoutId::Column);
    let text = std::fs::read_to_string(&path).unwrap();
    // The other output's malformed entry is not touched: it keeps its spelling.
    assert!(text.contains("HDMI-1: [column]"), "{text}");
}

#[test]
fn the_setter_refuses_an_unreadable_output_and_keeps_it_byte_for_byte() {
    for stored in ["[wide]", "future-layout"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        std::fs::write(&path, format!("tessera-output-layouts:\n  B: {stored}\n")).unwrap();
        let (mut config, _) = load_config(&path).unwrap();

        assert_eq!(
            config.set_output_layout("B", LayoutId::Wide, None),
            Err(MalformedExtension {
                key: OUTPUT_LAYOUTS_KEY
            }),
            "`B: {stored}` must be refused, not replaced"
        );
        // A neighbouring key is still edited normally.
        assert!(
            config
                .set_output_layout("A", LayoutId::Column, None)
                .unwrap()
        );
        save_config(&path, &config).unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(&format!("B: {stored}")), "{text}");
        let (reloaded, _) = load_config(&path).unwrap();
        assert_eq!(reloaded.output_layouts()["A"], LayoutId::Column);
        assert!(!reloaded.output_layouts().contains_key("B"));
    }
}

#[test]
fn a_retired_layout_remembered_per_output_reads_as_maximized() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tessera-output-layouts:\n  DP-1: fullscreen\n").unwrap();
    let (mut loaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(
        loaded.output_layouts().get("DP-1"),
        Some(&LayoutId::Maximized)
    );
    assert_eq!(diagnostics, Vec::new());
    assert_eq!(
        loaded.set_output_layout("DP-1", LayoutId::Maximized, None),
        Ok(false)
    );
}

#[test]
fn dismissed_layout_suggestions_load_without_an_unsupported_key_warning() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tessera-layout-suggestions:\n  DP-1: [portrait]\n").unwrap();
    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert!(
        diagnostics
            .iter()
            .all(|d| d.field.as_deref() != Some(tessera_config::LAYOUT_SUGGESTIONS_KEY)),
        "{diagnostics:?}"
    );
    save_config(&path, &loaded).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("DP-1:"), "{text}");
}

/// An output keeps its main pane, and the entry of every output the splits of each workspace.
#[test]
fn sizes_and_splits_round_trip_and_a_plain_name_means_the_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let sized = WorkspaceLayoutEntry {
        custom: None,
        layout: LayoutId::Tall,
        main_pane_ratio: Some(0.305),
        main_pane_count: Some(2),
    };
    let mut config = AppConfig::default();
    assert!(
        config
            .set_output_layout_entry("DP-1", sized.clone())
            .unwrap()
    );
    assert!(
        config
            .set_output_layout("DP-2", LayoutId::Wide, None)
            .unwrap()
    );
    let untouched = WorkspaceLayoutEntry::plain(LayoutId::Column);
    assert!(!config.set_every_output_entry(untouched.clone()).unwrap());
    let splits = |ratios: &[u16]| (0, "DP-1:column".to_owned(), ratios.to_vec());
    for (ratios, changed) in [
        (&[500, 500], false),
        (&[300, 700], true),
        (&[300, 700], false),
    ] {
        let (workspace, key, ratios) = splits(ratios);
        assert_eq!(
            config.set_every_output_splits(LayoutId::Column, workspace, &key, &[], &ratios),
            Ok(changed),
            "{ratios:?}"
        );
    }
    save_config(&path, &config).unwrap();

    let (loaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(diagnostics, Vec::new());
    let entries = loaded.output_layout_entries();
    assert_eq!(entries["DP-1"].main_pane_ratio, Some(0.305));
    assert_eq!(entries["DP-1"], sized);
    assert_eq!(entries["DP-2"], WorkspaceLayoutEntry::plain(LayoutId::Wide));
    assert_eq!(loaded.every_output_entry(), Some(untouched));
    assert_eq!(loaded.every_output_splits(), [splits(&[300, 700])]);
    assert_eq!(
        loaded.output_layouts().into_keys().collect::<Vec<_>>(),
        ["DP-1", "DP-2"],
        "the entry of every output names no output"
    );
}

#[test]
fn the_custom_layout_of_an_output_round_trips_and_ends_with_a_built_in_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let mut config = AppConfig::default();
    config
        .set_output_layout("DP-1", LayoutId::Wide, Some("spiral".into()))
        .unwrap();
    save_config(&path, &config).unwrap();

    let (mut loaded, diagnostics) = load_config(&path).unwrap();
    assert_eq!(diagnostics, Vec::new());
    let entry = &loaded.output_layout_entries()["DP-1"];
    assert_eq!(
        (entry.layout, entry.custom.as_deref()),
        (LayoutId::Wide, Some("spiral"))
    );

    loaded
        .set_output_layout("DP-1", LayoutId::Wide, None)
        .unwrap();
    save_config(&path, &loaded).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("DP-1: wide"), "{text}");
}

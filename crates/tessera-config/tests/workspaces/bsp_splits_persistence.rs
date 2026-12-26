// SPDX-License-Identifier: GPL-3.0-or-later
//! The BSP split positions live in the `tessera-workspace-layouts` extension
//! next to `main-pane-ratio`. Adding them must neither disturb a file that has
//! none nor discard a field this build does not know (unsupported fields are
//! never dropped), so an older or newer build keeps what it cannot read.

use tessera_config::{
    AppConfig, WORKSPACE_LAYOUTS_KEY, WorkspaceLayoutEntry, load_config, save_config,
};
use tessera_core::layout::LayoutId;

use crate::support::TempConfig;

/// A copy of a real user file: workspace 0 on bsp, per-output layouts, no
/// split keys.
const USER_FILE: &str = include_str!("../fixtures/user-workspace-layouts.yml");

fn load(text: &str) -> (tempfile::TempDir, std::path::PathBuf, AppConfig) {
    let temp = TempConfig::with(text);
    let (config, diagnostics) = temp.load();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    (temp.dir, temp.path, config)
}

#[test]
fn a_file_without_split_keys_is_saved_byte_for_byte() {
    let (_dir, path, config) = load(USER_FILE);
    save_config(&path, &config).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), USER_FILE);
}

#[test]
fn line_weights_round_trip_under_an_output_and_layout_key() {
    let (_dir, path, mut config) = load(USER_FILE);
    // Weights go far past the 900 of a split position, and live next to the
    // BSP splits of the same output without touching them.
    assert!(config.set_bsp_splits(0, "DP-0", &[], &[620, 380]).unwrap());
    assert!(
        config
            .set_bsp_splits(0, "DP-0:grid", &[], &[500, 4000, 500, 500, 500, 500])
            .unwrap()
    );
    save_config(&path, &config).unwrap();

    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let stored = reloaded.bsp_splits(0);
    assert_eq!(stored["DP-0"], vec![620, 380]);
    assert_eq!(stored["DP-0:grid"], vec![500, 4000, 500, 500, 500, 500]);

    // Back at the defaults, the weights leave the file again.
    let mut config = reloaded;
    assert!(
        config
            .set_bsp_splits(0, "DP-0:grid", &[], &[500; 6])
            .unwrap()
    );
    assert!(!config.bsp_splits(0).contains_key("DP-0:grid"));
}

/// An edit must store the weights the way a reload reads them back, so the
/// session's copy equals the saved file's and an unchanged re-save is a no-op.
#[test]
fn edited_splits_equal_the_config_reloaded_from_the_saved_file() {
    let (_dir, path, mut config) = load(USER_FILE);
    assert!(config.set_bsp_splits(0, "DP-0", &[], &[620, 380]).unwrap());
    save_config(&path, &config).unwrap();

    let (mut reloaded, _) = load_config(&path).unwrap();

    assert_eq!(reloaded, config);
    assert!(
        !reloaded
            .set_bsp_splits(0, "DP-0", &[], &[620, 380])
            .unwrap()
    );
}

/// Lists an earlier version left behind when a window took the whole screen
/// (monitor A in `column`, B in `grid`), beside splits a user dragged: two
/// whose sum an edge drag keeps, and one of the earlier version, which could
/// also grow a line alone.
const DAMAGED_FILE: &str = "tessera-workspace-layouts:
  \"0\":
    layout: grid
    bsp-splits:
      \"A:column\": # monitor A
        - 319
        - 9940
        - 125
      \"B:column\":
        - 854
        - 146
        - 500
      \"B:grid\":
        - 9984
        - 102
        - 500
        - 500
      \"C:column\": [500, 1166, 500]
      \"C:grid\":
        - 500
        - 528
        - 472
        - 500
window-margins: false
";

#[test]
fn line_weights_that_leave_a_strip_are_dropped_and_the_next_save_repairs_the_file() {
    let (_dir, path, mut config) = load(DAMAGED_FILE);
    let kept = [
        ("B:column".to_owned(), vec![854, 146, 500]),
        ("C:column".to_owned(), vec![500, 1166, 500]),
        ("C:grid".to_owned(), vec![500, 528, 472, 500]),
    ];
    assert_eq!(config.bsp_splits(0), kept.clone().into());
    // Reading repairs nothing on disk; only a save writes.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), DAMAGED_FILE);

    config.window_margins = true;
    save_config(&path, &config).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    for damaged in ["9940", "9984", "A:column", "B:grid"] {
        assert!(!saved.contains(damaged), "{damaged} is still in:\n{saved}");
    }
    for untouched in [
        "      \"B:column\":\n        - 854\n        - 146\n        - 500\n",
        "      \"C:column\": [500, 1166, 500]\n",
        "      \"C:grid\":\n        - 500\n        - 528\n        - 472\n        - 500\n",
    ] {
        assert!(
            saved.contains(untouched),
            "{untouched} changed in:\n{saved}"
        );
    }
    assert_eq!(load(&saved).2.bsp_splits(0), kept.into());
}

/// A split dragged on the same screen replaces the damaged list.
#[test]
fn a_new_split_takes_the_place_of_a_damaged_list() {
    let (_dir, path, mut config) = load(DAMAGED_FILE);
    assert!(
        config
            .set_bsp_splits(0, "A:column", &[], &[500, 600, 400])
            .unwrap()
    );
    save_config(&path, &config).unwrap();
    let (reloaded, _) = load_config(&path).unwrap();
    assert_eq!(reloaded.bsp_splits(0)["A:column"], vec![500, 600, 400]);
}

/// With nothing else under it, the emptied `bsp-splits` leaves the file too.
#[test]
fn a_file_with_only_damaged_lists_ends_without_the_split_key() {
    let (_dir, path, config) = load(
        "tessera-workspace-layouts:\n  \"0\":\n    layout: column\n    bsp-splits:\n      \"A:column\": [319, 9940, 125]\n",
    );
    save_config(&path, &config).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("bsp-splits"), "{saved}");
    assert_eq!(
        load(&saved).2.workspace_layouts().get(&0),
        Some(&LayoutId::Column)
    );
}

/// The split positions of a BSP tree are not line weights: 100 and 900 are
/// positions a drag may set.
#[test]
fn bsp_positions_at_their_limits_are_kept() {
    let (_dir, _path, config) = load(
        "tessera-workspace-layouts:\n  \"0\":\n    layout: bsp\n    bsp-splits:\n      A: [100, 900, 900]\n",
    );
    assert_eq!(config.bsp_splits(0)["A"], vec![100, 900, 900]);
}

#[test]
fn a_weight_above_the_limit_is_reported_and_kept() {
    let text = "tessera-workspace-layouts:\n  \"0\":\n    bsp-splits:\n      DP-0:grid: [500, 20000]\n    layout: grid\n";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, text).unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(!diagnostics.is_empty());
    assert!(config.bsp_splits(0).is_empty());
    save_config(&path, &config).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("20000"));
}

#[test]
fn saving_after_a_split_resize_adds_only_the_split_key() {
    let (_dir, path, mut config) = load(USER_FILE);
    assert!(config.set_bsp_splits(0, "DP-0", &[], &[620, 380]).unwrap());
    save_config(&path, &config).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();

    let old: Vec<&str> = USER_FILE.lines().collect();
    let new: Vec<&str> = saved.lines().collect();
    let mut added = Vec::new();
    let mut next = 0;
    for line in &new {
        if old.get(next) == Some(line) {
            next += 1;
        } else {
            added.push(*line);
        }
    }
    assert_eq!(next, old.len(), "an existing line changed or vanished");
    assert_eq!(
        added,
        [
            "    bsp-splits:",
            "      DP-0:",
            "      - 620",
            "      - 380"
        ]
    );

    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(reloaded.bsp_splits(0)["DP-0"], vec![620, 380]);
    assert!(reloaded.bsp_splits(1).is_empty());
}

#[test]
fn default_splits_are_not_stored_and_forgetting_restores_the_file() {
    let (_dir, path, mut config) = load(USER_FILE);
    assert!(!config.set_bsp_splits(0, "DP-0", &[], &[500, 500]).unwrap());
    assert!(config.set_bsp_splits(0, "DP-0", &[], &[700]).unwrap());
    assert!(config.set_bsp_splits(0, "DP-0", &[], &[500]).unwrap());
    assert!(!config.set_bsp_splits(0, "DP-0", &[], &[500]).unwrap());
    save_config(&path, &config).unwrap();
    // Workspace 0 keeps the mapping form: only the split keys went away.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), USER_FILE);
}

#[test]
fn a_workspace_without_an_entry_stores_nothing() {
    let mut config = AppConfig::default();
    assert!(!config.set_bsp_splits(4, "DP-0", &[], &[700]).unwrap());
}

#[test]
fn a_plain_layout_entry_grows_into_the_mapping_form() {
    let (_dir, path, mut config) = load("tessera-workspace-layouts:\n  \"1\": bsp\n");
    assert!(config.set_bsp_splits(1, "HDMI-1", &[], &[300]).unwrap());
    save_config(&path, &config).unwrap();
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(reloaded.workspace_layouts().get(&1), Some(&LayoutId::Bsp));
    assert_eq!(reloaded.bsp_splits(1)["HDMI-1"], vec![300]);
}

const FUTURE_FILE: &str = "tessera-workspace-layouts:
  \"0\":
    bsp-splits:
      DP-0:
      - 620
    future-key:
    - 1
    - 2
    glow:
      depth: 2
    layout: bsp
    outputs:
      DP-0:
        future-output-key: true
        layout: column
";

/// What `FUTURE_FILE` carries that this build does not read.
const FUTURE_FILE_UNSUPPORTED: [&str; 3] = [
    "tessera-workspace-layouts[0].future-key",
    "tessera-workspace-layouts[0].glow",
    "tessera-workspace-layouts[0].outputs.DP-0.future-output-key",
];

fn assert_only_future_keys_reported(diagnostics: &[tessera_config::ConfigDiagnostic]) {
    let fields: Vec<_> = diagnostics
        .iter()
        .filter_map(|d| d.field.as_deref())
        .collect();
    assert_eq!(fields, FUTURE_FILE_UNSUPPORTED, "{diagnostics:?}");
    assert!(
        diagnostics
            .iter()
            .all(|d| d.code == "error-config-unsupported-key")
    );
}

#[test]
fn unknown_keys_next_to_the_splits_survive_a_load_and_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, FUTURE_FILE).unwrap();
    let (mut config, diagnostics) = load_config(&path).unwrap();
    assert_only_future_keys_reported(&diagnostics);
    save_config(&path, &config).unwrap();
    // The block comes back exactly as it was written, unknown keys included.
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .ends_with(FUTURE_FILE)
    );

    // What this build writes around them keeps them, too: the same
    // preservation path an older binary uses for the split keys.
    assert!(
        config
            .set_workspace_layout_entry(
                0,
                WorkspaceLayoutEntry {
                    layout: LayoutId::Bsp,
                    main_pane_ratio: Some(0.7),
                    main_pane_count: None,
                    custom: None,
                },
            )
            .unwrap()
    );
    assert!(config.set_bsp_splits(0, "DP-2", &[], &[400]).unwrap());
    assert!(
        config
            .set_workspace_output_layout_entry(
                0,
                "DP-0",
                WorkspaceLayoutEntry {
                    layout: LayoutId::Wide,
                    main_pane_ratio: None,
                    main_pane_count: None,
                    custom: None,
                },
            )
            .unwrap()
    );
    save_config(&path, &config).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    for kept in [
        "glow:",
        "future-key:",
        "future-output-key:",
        "- 620",
        "- 400",
    ] {
        assert!(saved.contains(kept), "{kept} was discarded:\n{saved}");
    }
    let (reloaded, diagnostics) = load_config(&path).unwrap();
    assert_only_future_keys_reported(&diagnostics);
    assert_eq!(reloaded.bsp_splits(0)["DP-0"], vec![620]);
    assert_eq!(reloaded.bsp_splits(0)["DP-2"], vec![400]);
}

#[test]
fn malformed_splits_are_reported_skipped_and_kept() {
    let text = "tessera-workspace-layouts:
  \"0\":
    bsp-splits:
      DP-0: [50, 600]
    layout: bsp
";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, text).unwrap();
    let (config, diagnostics) = load_config(&path).unwrap();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.field.as_deref() == Some(WORKSPACE_LAYOUTS_KEY)),
        "{diagnostics:?}"
    );
    assert!(config.bsp_splits(0).is_empty());
    save_config(&path, &config).unwrap();
    // Nothing changed, so the malformed value stays as the user wrote it.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
}

#[test]
fn the_setter_refuses_unreadable_splits_and_keeps_them_byte_for_byte() {
    use tessera_config::{MalformedExtension, RawValue};

    for (key, value) in [("A", "[bogus]"), ("A", "[50]"), ("A:grid", "[20000]")] {
        for ratios in [&[500][..], &[700][..]] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("tessera.yml");
            std::fs::write(
                &path,
                format!(
                    "tessera-workspace-layouts:\n  \"0\":\n    layout: bsp\n    bsp-splits:\n      {key}: {value}\n"
                ),
            )
            .unwrap();
            let (mut config, _) = load_config(&path).unwrap();
            let RawValue::Mapping(workspaces) = &config.extra[WORKSPACE_LAYOUTS_KEY] else {
                panic!("workspace layouts must remain a mapping");
            };
            let RawValue::Mapping(workspace) = &workspaces["0"] else {
                panic!("workspace must remain a mapping");
            };
            let RawValue::Mapping(splits) = &workspace["bsp-splits"] else {
                panic!("split positions must remain a mapping");
            };
            let original = splits[key].clone();
            assert!(!config.bsp_splits(0).contains_key(key));
            assert_eq!(
                config.set_bsp_splits(0, key, &[], ratios),
                Err(MalformedExtension {
                    key: WORKSPACE_LAYOUTS_KEY
                })
            );
            assert!(config.set_bsp_splits(0, "B", &[], &[700]).unwrap());
            save_config(&path, &config).unwrap();
            let (mut saved, _) = load_config(&path).unwrap();
            let RawValue::Mapping(workspaces) = &saved.extra[WORKSPACE_LAYOUTS_KEY] else {
                panic!("workspace layouts must remain a mapping");
            };
            let RawValue::Mapping(workspace) = &workspaces["0"] else {
                panic!("workspace must remain a mapping");
            };
            let RawValue::Mapping(splits) = &workspace["bsp-splits"] else {
                panic!("split positions must remain a mapping");
            };
            assert_eq!(splits[key], original);
            assert_eq!(saved.bsp_splits(0)["B"], vec![700]);
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(text.contains(&format!("{key}: {value}")), "{text}");
            // Forgetting is refused as well: the unreadable value is never removed.
            let before_forget = saved.extra[WORKSPACE_LAYOUTS_KEY].clone();
            assert_eq!(
                saved.set_bsp_splits(0, key, &[], &[]),
                Err(MalformedExtension {
                    key: WORKSPACE_LAYOUTS_KEY
                })
            );
            assert_eq!(saved.extra[WORKSPACE_LAYOUTS_KEY], before_forget);
        }
    }
}

/// The flips of a tree are stored only when one split is flipped, beside the positions, for an
/// area and for the entry every output shares.
#[test]
fn flipped_splits_round_trip_and_leave_with_the_last_flip() {
    let (_dir, path, mut config) = load(USER_FILE);
    assert!(
        !config
            .set_bsp_flips(0, "DP-0", &[], &[false, false])
            .unwrap()
    );
    assert!(
        !config
            .set_every_output_flips(LayoutId::Bsp, 0, "DP-0", &[], &[false])
            .unwrap()
    );
    save_config(&path, &config).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), USER_FILE);

    assert!(
        config
            .set_bsp_flips(0, "DP-0", &[], &[false, true])
            .unwrap()
    );
    assert!(
        !config
            .set_bsp_flips(0, "DP-0", &[], &[false, true])
            .unwrap()
    );
    assert!(
        config
            .set_every_output_flips(LayoutId::Bsp, 1, "DP-0", &[], &[true])
            .unwrap()
    );
    save_config(&path, &config).unwrap();

    let (mut reloaded, diagnostics) = load_config(&path).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(reloaded, config);
    assert_eq!(reloaded.bsp_flips(0)["DP-0"], [false, true]);
    assert!(reloaded.bsp_splits(0).is_empty());
    assert_eq!(
        reloaded.every_output_flips(),
        [(1, "DP-0".to_owned(), vec![true])]
    );

    assert!(
        reloaded
            .set_bsp_flips(0, "DP-0", &[], &[false, false])
            .unwrap()
    );
    assert!(
        reloaded
            .set_every_output_flips(LayoutId::Bsp, 1, "DP-0", &[], &[false])
            .unwrap()
    );
    save_config(&path, &reloaded).unwrap();
    assert!(
        !std::fs::read_to_string(&path)
            .unwrap()
            .contains("bsp-flipped")
    );
}

#[test]
fn unreadable_flips_are_reported_and_kept() {
    for flips in ["{ A: [true, 1] }", "[true]"] {
        let temp = TempConfig::with(&format!(
            "tessera-workspace-layouts:\n  \"0\": {{ layout: bsp, bsp-flipped: {flips} }}\n"
        ));
        let (mut config, diagnostics) = temp.load();
        let codes: Vec<_> = diagnostics.iter().map(|d| d.code.as_str()).collect();
        assert_eq!(codes, ["error-config-layout-flips-shape"], "{flips}");
        assert!(config.bsp_flips(0).is_empty());
        assert!(
            config.set_bsp_flips(0, "A", &[], &[true]).is_err(),
            "{flips}"
        );
        save_config(&temp.path, &config).unwrap();
        assert!(std::fs::read_to_string(&temp.path).unwrap().contains(flips));
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Entries stored under an earlier name of a monitor stay in effect and stay in the file.

use tessera_config::{
    AppConfig, LAYOUT_SUGGESTIONS_KEY, MonitorNames, RawValue, WorkspaceLayoutEntry,
    overlay_for_monitors,
};
use tessera_core::layout::LayoutId;
use tessera_settings::ProfileOverlay;

use crate::support::TempConfig;

const KEY: &str = "del-a0b1-0012ab34";
const KEY_DP_1: &str = "del-a0b1-0012ab34-dp-1";
const KEY_DP_2: &str = "del-a0b1-0012ab34-dp-2";

/// Every place of the file that has the name of a monitor, with an option this build does not
/// know, one entry it cannot read and one of a monitor that is not connected.
const OLD_FILE: &str = "tessera-output-layouts:
  \"*\":
    layout: tall
    bsp-splits: {3/DP-1: [620], '3/DP-1:grid': [700, 300]}
    bsp-flipped: {3/DP-1: [true]}
  DP-1: {layout: wide, from-a-newer-build: 7}
  DP-10: tall
  HDMI-1: a-layout-of-a-newer-build
tessera-workspace-layouts:
  \"2\":
    layout: bsp
    outputs: {DP-1: column}
    bsp-splits: {DP-1: [620], 'DP-1:grid': [700, 300]}
    bsp-flipped: {DP-1: [true]}
tessera-layout-suggestions:
  DP-1: [portrait]
";

fn load(text: &str) -> AppConfig {
    let (config, _) = TempConfig::with(text).load();
    config
}

fn alone() -> MonitorNames {
    MonitorNames {
        names: [KEY, KEY_DP_1, "port-dp-1", "DP-1"]
            .map(str::to_owned)
            .into(),
        with_handle: Some(KEY_DP_1.to_owned()),
    }
}

fn twins() -> [MonitorNames; 2] {
    [
        (KEY_DP_1, "port-dp-1", "DP-1"),
        (KEY_DP_2, "port-dp-2", "DP-2"),
    ]
    .map(|(key, port, raw)| MonitorNames {
        names: [key, port, raw, KEY].map(str::to_owned).into(),
        with_handle: None,
    })
}

fn layout(config: &AppConfig, name: &str) -> Option<&'static str> {
    config.output_layouts().get(name).map(|layout| layout.key())
}

#[test]
fn a_monitor_gets_what_every_place_of_the_file_has_under_its_older_name() {
    // One name for each system; the last two are of macOS.
    for older in [
        "DP-1",
        r"\\.\DISPLAY1",
        "37D8832A-2D66-02CA-B9F7-8F30A301B230",
        "Display 2",
    ] {
        every_place_is_read(older);
    }
}

fn every_place_is_read(older: &str) {
    let old = load(&OLD_FILE.replace("DP-1", older));
    let mut config = old.clone();
    let mut monitor = alone();
    monitor.names.push(older.to_owned());
    config.adopt_monitor_names(&[monitor]);

    assert_eq!(layout(&config, KEY), Some("wide"));
    assert_eq!(config.bsp_splits(2)[KEY], [620]);
    assert_eq!(config.bsp_splits(2)[&format!("{KEY}:grid")], [700, 300]);
    assert_eq!(config.bsp_flips(2)[KEY], [true]);
    let entries = config.workspace_output_layout_entries(2);
    assert_eq!(entries[KEY], entries[older]);
    assert!(
        config
            .every_output_splits()
            .contains(&(3, KEY.into(), vec![620]))
    );
    assert!(
        config
            .every_output_splits()
            .contains(&(3, format!("{KEY}:grid"), vec![700, 300]))
    );
    assert!(
        config
            .every_output_flips()
            .contains(&(3, KEY.into(), vec![true]))
    );
    let Some(RawValue::Mapping(dismissed)) = config.extra.get(LAYOUT_SUGGESTIONS_KEY) else {
        panic!("the dismissals are gone");
    };
    assert_eq!(dismissed[KEY], dismissed[older]);

    // The unknown option goes along, and every old entry is still there.
    let entry = WorkspaceLayoutEntry::plain(LayoutId::Tall);
    assert!(config.set_output_layout_entry(KEY, entry).unwrap());
    let stored = |config: &AppConfig, name: &str| match &config.extra["tessera-output-layouts"] {
        RawValue::Mapping(entries) => entries[name].clone(),
        other => panic!("{other:?}"),
    };
    let RawValue::Mapping(fields) = stored(&config, KEY) else {
        panic!("the unknown option is gone");
    };
    assert!(fields.contains_key("from-a-newer-build"));
    for name in [older, &format!("{older}0"), "HDMI-1"] {
        assert_eq!(stored(&config, name), stored(&old, name));
    }
}

#[test]
fn an_entry_under_the_key_is_not_replaced() {
    let mut config = load(&format!(
        "tessera-output-layouts: {{{KEY}: tall, DP-1: wide}}\n"
    ));
    let before = config.clone();
    config.adopt_monitor_names(&[alone()]);
    assert_eq!(config, before);
}

#[test]
fn equal_monitors_read_the_names_of_their_ports_before_the_one_of_both() {
    let mut config = load(&format!(
        "tessera-output-layouts: {{{KEY}: tall, DP-2: wide}}\n"
    ));
    config.adopt_monitor_names(&twins());
    assert_eq!(layout(&config, KEY_DP_1), Some("tall"));
    assert_eq!(layout(&config, KEY_DP_2), Some("wide"));
}

/// Without the second entry, the older `DP-1` would win once an equal monitor is connected.
#[test]
fn a_change_alone_is_still_in_effect_beside_an_equal_monitor() {
    let mut config = load("tessera-output-layouts: {DP-1: wide, DP-2: grid}\n");
    config.adopt_monitor_names(&[alone()]);
    let entry = WorkspaceLayoutEntry::plain(LayoutId::Tall);
    config.set_output_layout_entry(KEY, entry).unwrap();
    config.keep_entries_with_handle(&[alone()]);
    assert_eq!(layout(&config, "DP-1"), Some("wide"));

    config.adopt_monitor_names(&twins());
    assert_eq!(layout(&config, KEY_DP_1), Some("tall"));
    assert_eq!(layout(&config, KEY_DP_2), Some("grid"));
}

#[test]
fn a_file_without_an_older_name_gets_no_second_entry() {
    let mut config = load(&format!("tessera-output-layouts: {{{KEY}: tall}}\n"));
    config.keep_entries_with_handle(&[alone()]);
    assert_eq!(layout(&config, KEY_DP_1), None);
}

/// A list that is removed would come back from the older name at the next start.
#[test]
fn default_lists_are_stored_while_the_file_has_older_ones() {
    let mut config = load(OLD_FILE);
    config.adopt_monitor_names(&[alone()]);
    let older = ["DP-1".to_owned()];
    let older_grid = ["DP-1:grid".to_owned()];
    let grid = format!("{KEY}:grid");
    let bsp = LayoutId::Bsp;
    config.set_bsp_splits(2, KEY, &older, &[500]).unwrap();
    config
        .set_bsp_splits(2, &grid, &older_grid, &[500; 2])
        .unwrap();
    config.set_bsp_flips(2, KEY, &older, &[false]).unwrap();
    config
        .set_every_output_splits(bsp, 3, KEY, &older, &[500])
        .unwrap();
    config
        .set_every_output_flips(bsp, 3, KEY, &older, &[false])
        .unwrap();
    let saved = config.clone();
    config.adopt_monitor_names(&[alone()]);

    assert_eq!(config, saved);
    assert_eq!(config.bsp_splits(2)[KEY], [500]);
    assert_eq!(config.bsp_splits(2)[&grid], [500, 500]);
    assert_eq!(config.bsp_flips(2)[KEY], [false]);
    assert!(
        config
            .every_output_splits()
            .contains(&(3, KEY.into(), vec![500]))
    );
    assert!(
        config
            .every_output_flips()
            .contains(&(3, KEY.into(), vec![false]))
    );
}

/// A profile that names the port sets the layout of the monitor, and none of its names gets the
/// value of the profile in the file.
#[test]
fn a_profile_sets_the_layout_under_every_name_and_leaves_the_file() {
    let mut file = load("tessera-output-layouts: {DP-1: wide}\n");
    file.adopt_monitor_names(&[alone()]);
    let overlay = ProfileOverlay {
        output_layouts: [("DP-1", "column"), ("DP-7", "grid")]
            .map(|(name, layout)| (name.to_owned(), layout.to_owned()))
            .into(),
        ..ProfileOverlay::default()
    };
    let overlay = overlay_for_monitors(overlay, &[alone()]);
    assert_eq!(overlay.output_layouts["DP-7"], "grid");
    assert!(!overlay.output_layouts.contains_key("DP-1"));

    let mut session = file.with_profile(&overlay);
    assert_eq!(layout(&session, KEY), Some("column"));
    session.keep_entries_with_handle(&[alone()]);
    assert_eq!(session.without_profile(&overlay, &file), file);

    // A layout the user chooses while the profile is active is kept, for both names.
    let entry = WorkspaceLayoutEntry::plain(LayoutId::Tall);
    session.set_output_layout_entry(KEY, entry).unwrap();
    session.keep_entries_with_handle(&[alone()]);
    let saved = session.without_profile(&overlay, &file);
    assert_eq!(layout(&saved, KEY), Some("tall"));
    assert_eq!(layout(&saved, KEY_DP_1), Some("tall"));
    assert_eq!(layout(&saved, "DP-1"), Some("wide"));
}

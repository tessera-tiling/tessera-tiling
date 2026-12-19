// SPDX-License-Identifier: GPL-3.0-or-later
//! `active-layout`: the layout in use, kept apart from the `layouts` cycle.

use std::fs;

use crate::support::TempConfig;

use tessera_config::{RawValue, load_config, save_config};
use tessera_core::layout::LayoutId;

fn load(
    yaml: &str,
) -> (
    tempfile::TempDir,
    std::path::PathBuf,
    tessera_config::AppConfig,
) {
    let temp = TempConfig::with(yaml);
    let (config, _) = temp.load();
    (temp.dir, temp.path, config)
}

#[test]
fn an_absent_key_means_no_layout_in_use() {
    let (_dir, _path, config) = load("layouts: [tall, wide]\n");
    assert_eq!(config.active_layout(), None);
}

#[test]
fn a_layout_of_the_cycle_is_the_layout_in_use() {
    let (_dir, _path, config) = load("layouts: [tall, wide, column]\nactive-layout: wide\n");
    assert_eq!(config.active_layout(), Some(LayoutId::Wide));
}

#[test]
fn a_layout_outside_the_cycle_is_still_the_layout_in_use() {
    let (_dir, _path, config) = load("layouts: [tall, wide]\nactive-layout: column\n");
    assert_eq!(config.active_layout(), Some(LayoutId::Column));
    assert_eq!(config.layouts, [LayoutId::Tall, LayoutId::Wide]);
}
#[test]
fn an_unknown_layout_key_is_reported_and_a_known_or_empty_one_is_not() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = dir.path().join("config.yml");
    let diagnostics_of = |yaml: &str| {
        fs::write(&path, yaml).expect("write config");
        load_config(&path).expect("load config").1
    };

    let reported = diagnostics_of("layouts: [tall, wide]\nactive-layout: from-the-future\n");
    assert_eq!(reported.len(), 1, "{reported:?}");
    assert_eq!(reported[0].code, "error-config-unknown-preference-value");
    assert_eq!(reported[0].field.as_deref(), Some("active-layout"));
    assert_eq!(reported[0].detail, "from-the-future");
    assert!(
        tessera_i18n::manifest::catalog_ids().contains(reported[0].code.as_str()),
        "the id must exist in every catalog"
    );

    for quiet in [
        "layouts: [tall, wide]\nactive-layout: wide\n",
        "layouts: [tall, wide]\nactive-layout: column\n",
        "layouts: [tall, wide]\nactive-layout: ''\n",
        "layouts: [tall, wide]\n",
    ] {
        let diagnostics = diagnostics_of(quiet);
        assert!(diagnostics.is_empty(), "{quiet:?}: {diagnostics:?}");
    }
}

#[test]
fn an_unknown_or_malformed_value_is_kept_in_the_file_and_reads_as_none() {
    for yaml in [
        "layouts: [tall, wide]\nactive-layout: from-the-future\n",
        "layouts: [tall, wide]\nactive-layout: 3\n",
    ] {
        let (_dir, path, mut config) = load(yaml);
        assert_eq!(config.active_layout(), None, "{yaml:?}");
        save_config(&path, &config).expect("save");
        let text = fs::read_to_string(&path).expect("read back");
        assert!(
            text.contains("active-layout: from-the-future") || text.contains("active-layout: 3"),
            "the stored value must survive a save: {text}"
        );
        // Choosing a layout replaces it.
        let mut prefs = config.preferences().expect("preferences");
        prefs.active_layout = "wide".to_owned();
        config.set_preferences(&prefs).expect("set");
        assert_eq!(config.active_layout(), Some(LayoutId::Wide));
    }
}

#[test]
fn saving_the_layout_in_use_does_not_touch_the_cycle_order() {
    let (_dir, path, mut config) = load("layouts: [tall, wide, column]\nfuture: 1\n");
    let mut prefs = config.preferences().expect("preferences");
    prefs.active_layout = "wide".to_owned();
    config.set_preferences(&prefs).expect("set");
    assert_eq!(
        config.extra["active-layout"],
        RawValue::String("wide".into())
    );
    save_config(&path, &config).expect("save");

    let (reloaded, _) = load_config(&path).expect("reload");
    assert_eq!(
        reloaded.layouts,
        [LayoutId::Tall, LayoutId::Wide, LayoutId::Column]
    );
    assert_eq!(reloaded.active_layout(), Some(LayoutId::Wide));
    assert!(fs::read_to_string(&path).unwrap().contains("future: 1"));
}

#[test]
fn a_retired_layout_in_use_reads_as_maximized_without_a_diagnostic() {
    let temp = TempConfig::with("layouts: [tall, maximized]\nactive-layout: fullscreen\n");
    let (config, diagnostics) = temp.load();
    assert_eq!(config.active_layout(), Some(LayoutId::Maximized));
    assert_eq!(diagnostics, Vec::new());
}

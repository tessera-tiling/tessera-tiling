// SPDX-License-Identifier: GPL-3.0-or-later
//! Retired layout spellings: a stored `fullscreen` reads as `maximized`,
//! silently, and the next save writes the new spelling.

use tessera_config::{CommandBinding, OUTPUT_LAYOUTS_KEY, load_config};
use tessera_core::layout::LayoutId;

use super::saved_by_a_session;

fn loaded(
    text: &str,
) -> (
    tessera_config::AppConfig,
    Vec<tessera_config::ConfigDiagnostic>,
) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, text).unwrap();
    load_config(&path).unwrap()
}

#[test]
fn a_retired_layout_in_the_cycle_reads_as_maximized_without_a_diagnostic() {
    let (config, diagnostics) = loaded("layouts: [tall, fullscreen, maximized, column]\n");

    assert_eq!(
        config.layouts,
        vec![LayoutId::Tall, LayoutId::Maximized, LayoutId::Column]
    );
    assert_eq!(config.unknown_layouts, Vec::<String>::new());
    assert_eq!(diagnostics, Vec::new());
}

#[test]
fn a_save_rewrites_a_retired_layout_in_the_cycle() {
    let saved = saved_by_a_session(
        "layouts: [tall, fullscreen, maximized, column]\n",
        |config| config.window_max_count = 6,
    );

    let text = saved.text();
    assert!(!text.contains("fullscreen"), "{text}");
    assert!(text.contains("maximized"), "{text}");
    let (reloaded, diagnostics) = saved.reloaded();
    assert_eq!(
        reloaded.layouts,
        vec![LayoutId::Tall, LayoutId::Maximized, LayoutId::Column]
    );
    assert_eq!(diagnostics, Vec::new());
}

#[test]
fn a_save_rewrites_a_retired_active_layout() {
    let saved = saved_by_a_session(
        "layouts: [tall, maximized]\nactive-layout: fullscreen\n",
        |config| config.window_max_count = 6,
    );

    let text = saved.text();
    assert!(!text.contains("fullscreen"), "{text}");
    assert!(text.contains("active-layout: maximized"), "{text}");
    assert_eq!(
        saved.reloaded().0.active_layout(),
        Some(LayoutId::Maximized)
    );
}

#[test]
fn a_save_rewrites_retired_layouts_remembered_per_output_and_workspace() {
    let saved = saved_by_a_session(
        "tessera-output-layouts:\n  DP-1: fullscreen\n\
         tessera-workspace-layouts:\n  \"1\": fullscreen\n  \"2\":\n    layout: fullscreen\n    outputs:\n      DP-1: fullscreen\n",
        |config| config.window_max_count = 6,
    );

    let text = saved.text();
    assert!(!text.contains("fullscreen"), "{text}");
    let (reloaded, diagnostics) = saved.reloaded();
    assert_eq!(
        reloaded.output_layouts().get("DP-1"),
        Some(&LayoutId::Maximized)
    );
    assert_eq!(
        reloaded.workspace_layouts().get(&1),
        Some(&LayoutId::Maximized)
    );
    assert_eq!(
        reloaded.workspace_layouts().get(&2),
        Some(&LayoutId::Maximized)
    );
    assert!(
        diagnostics
            .iter()
            .all(|d| d.field.as_deref() != Some(OUTPUT_LAYOUTS_KEY)),
        "{diagnostics:?}"
    );
}

#[test]
fn a_save_moves_a_retired_shortcut_key_to_its_new_name() {
    let saved = saved_by_a_session(
        "select-fullscreen-layout:\n  mod: mod1\n  key: x\n",
        |config| config.window_max_count = 6,
    );

    let text = saved.text();
    assert!(!text.contains("select-fullscreen-layout"), "{text}");
    assert!(text.contains("select-maximized-layout"), "{text}");
    let (reloaded, _) = saved.reloaded();
    match &reloaded.bindings().unwrap().commands["select-maximized-layout"] {
        CommandBinding::Key(binding) => assert_eq!(binding.key, "x"),
        CommandBinding::Disabled => panic!("the user's chord must stay bound"),
    }
}

#[test]
fn a_save_rewrites_a_retired_layout_in_a_saved_preset() {
    let saved = saved_by_a_session(
        "presets:\n  focus:\n    layout: fullscreen\n    main_pane_ratio: 0.5\n    main_pane_count: 1\n",
        |config| config.window_max_count = 6,
    );

    let text = saved.text();
    assert!(!text.contains("fullscreen"), "{text}");
    let (reloaded, diagnostics) = saved.reloaded();
    assert_eq!(
        reloaded.presets().get("focus").map(|preset| preset.layout),
        Some(LayoutId::Maximized)
    );
    assert_eq!(diagnostics, Vec::new());
}

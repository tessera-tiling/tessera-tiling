// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs;

use tessera_config::load_config;
use tessera_core::layout::LayoutId;

#[test]
fn config_projects_layout_and_runtime_flags_while_preserving_unknown_yaml() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    fs::write(
        &path,
        "layouts: [wide]\nfocus-follows-mouse: true\nnew-windows-to-main: true\nwindow-resize-step: 75\nwindow-minimum-width: 640\nwindow-minimum-height: 480\nfuture-option: { enabled: true }\n",
    )
    .unwrap();
    let (config, _) = load_config(&path).unwrap();

    let settings = config.project().unwrap();

    assert_eq!(settings.layouts.as_slice(), [LayoutId::Wide]);
    assert!(settings.focus_follows_mouse);
    assert!(settings.new_windows_to_main);
    assert_eq!(settings.resize_step, 0.75);
    assert_eq!(settings.window_minimum_size.width, 640);
    assert_eq!(settings.window_minimum_size.height, 480);
    assert!(config.extra.contains_key("future-option"));
}

#[test]
fn the_builtin_display_padding_preference_reaches_the_core_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    fs::write(
        &path,
        "layouts: [wide]\ndisable-padding-on-builtin-display: true\n",
    )
    .unwrap();
    let (config, _) = load_config(&path).unwrap();

    let settings = config.project().unwrap();

    assert!(settings.disable_padding_on_builtin_display);
}

#[test]
fn the_hud_preferences_reach_the_core_runtime_state() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    fs::write(
        &path,
        "layouts: [wide]\nenables-layout-hud: false\nenables-layout-hud-on-space-change: false\nenables-window-count-hud: true\n",
    )
    .unwrap();
    let (config, _) = load_config(&path).unwrap();

    let settings = config.project().unwrap();

    assert!(!settings.layout_hud);
    assert!(!settings.layout_hud_on_space_change);
    assert!(settings.window_count_hud);
}

#[test]
fn the_width_limit_preferences_reach_the_core_layout_request() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    fs::write(
        &path,
        "layouts: [centered]\ncentered-max-width-percent: 45\nadaptive-column-min-width-mm: 500\n",
    )
    .unwrap();
    let (config, _) = load_config(&path).unwrap();

    let settings = config.project().unwrap();

    assert_eq!(
        settings.width_limits,
        tessera_core::layout::WidthLimits {
            centered_max_percent: 45,
            adaptive_min_column_mm: 500,
        }
    );
}

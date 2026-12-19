// SPDX-License-Identifier: GPL-3.0-or-later
//! Projection of window-frame margin settings into the pure core.

use std::fs;

use crate::support::TempConfig;

use tessera_config::{AppConfig, load_config, save_config};

#[test]
fn yaml_margins_project_independently_from_screen_padding_and_round_trip() {
    let temp = TempConfig::with("");
    fs::write(
        &temp.path,
        "layouts: [tall]\nwindow-margins: true\nsmart-window-margins: true\nwindow-margin-size: 13\nscreen-padding-top: 2\nscreen-padding-right: 3\nscreen-padding-bottom: 5\nscreen-padding-left: 7\n",
    )
    .expect("write config");

    let (config, diagnostics) = load_config(&temp.path).expect("load config");
    assert!(diagnostics.is_empty());
    let frame_margins = config.window_frame_margins();
    assert!(frame_margins.enabled);
    assert!(frame_margins.smart);
    assert_eq!(frame_margins.size, 13);
    assert_eq!(config.layout_options().margins.top, 2);
    assert_eq!(config.layout_options().margins.right, 3);
    assert_eq!(config.layout_options().margins.bottom, 5);
    assert_eq!(config.layout_options().margins.left, 7);

    save_config(&temp.path, &config).expect("save config");
    let (reloaded, diagnostics) = load_config(&temp.path).expect("reload config");
    assert!(diagnostics.is_empty());
    assert_eq!(reloaded.window_frame_margins(), frame_margins);
    assert_eq!(
        reloaded.layout_options().margins,
        config.layout_options().margins
    );
}

#[test]
fn disabled_window_margins_keep_smart_flag_and_size_without_changing_padding() {
    let config = AppConfig {
        window_margins: false,
        smart_window_margins: true,
        window_margin_size: 9,
        screen_padding_left: 4,
        ..AppConfig::default()
    };

    let projected = config.window_frame_margins();
    assert!(!projected.enabled);
    assert!(projected.smart);
    assert_eq!(projected.size, 9);
    assert_eq!(config.layout_options().margins.left, 4);
}

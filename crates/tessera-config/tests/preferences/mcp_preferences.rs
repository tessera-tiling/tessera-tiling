// SPDX-License-Identifier: GPL-3.0-or-later
//! The MCP preference keys: off and read-only by default, strict about the
//! mode, and spelling-preserving on a round trip.

use std::fs;

use crate::support::TempConfig;

use tessera_config::{AppConfig, RawValue, save_config, validate_raw_value};
use tessera_settings::McpMode;

fn load(text: &str) -> (tempfile::TempDir, std::path::PathBuf, AppConfig, usize) {
    let temp = TempConfig::with(text);
    let (config, diagnostics) = temp.load();
    (temp.dir, temp.path, config, diagnostics.len())
}

#[test]
fn mcp_keys_default_to_off_and_read_only() {
    let (_dir, _path, config, diagnostics) = load("");
    assert!(!config.mcp_enabled());
    assert_eq!(config.mcp_mode(), McpMode::ReadOnly);
    assert_eq!(diagnostics, 0);
}

#[test]
fn mcp_keys_are_read_from_the_document() {
    let (_dir, _path, config, diagnostics) = load(
        "mcp-enabled: true\nmcp-mode: control\nmcp-allowed-tools: [list_windows, focus_window]\n",
    );
    assert_eq!(diagnostics, 0);
    assert!(config.mcp_enabled());
    assert_eq!(config.mcp_mode(), McpMode::Control);
    assert_eq!(config.mcp_allowed_tools(), ["list_windows", "focus_window"]);
}

#[test]
fn mcp_mode_rejects_unknown_values() {
    let error = validate_raw_value("mcp-mode", &RawValue::String("admin".into())).unwrap_err();
    assert!(error.to_string().contains("admin"), "{error}");
    // A file with an unknown mode is reported and reads as the safe default.
    let (_dir, _path, config, diagnostics) = load("mcp-mode: admin\n");
    assert_eq!(diagnostics, 1);
    assert_eq!(config.mcp_mode(), McpMode::ReadOnly);
}

#[test]
fn mcp_keys_round_trip_preserving_spelling() {
    let source = "mcp-enabled: true\nmcp-mode: control\nmcp-allowed-tools:\n- list_windows\n";
    let (_dir, path, mut config, _) = load(&format!("{source}window-resize-step: 10\n"));
    let mut prefs = config.preferences().unwrap();
    prefs.mouse_follows_focus = true;
    config.set_preferences(&prefs).unwrap();
    save_config(&path, &config).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("mcp-enabled: true"), "{saved}");
    assert!(saved.contains("mcp-mode: control"), "{saved}");
    assert!(saved.contains("list_windows"), "{saved}");
    assert!(saved.contains("window-resize-step: 10\n"), "{saved}");
}

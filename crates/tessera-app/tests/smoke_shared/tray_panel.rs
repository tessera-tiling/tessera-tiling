// SPDX-License-Identifier: GPL-3.0-or-later
//! Observe the session's real panel, not the menu exported by the controller.

use std::process::Command;

use tessera_app_test_support::harness::{test_env, ui_plugin};

pub fn run(profile: &str, desktop: &str) {
    let name = "tray_panel_reads_the_realized_menu";
    if !test_env::require_profile(name, &[profile]) {
        return;
    }
    let (provider, plugins) = match desktop {
        "GNOME" => ("adwaita", ui_plugin::dir(env!("CARGO_TARGET_TMPDIR"))),
        "KDE" => ("qt", ui_plugin::qt_dir(env!("CARGO_TARGET_TMPDIR"))),
        _ => ("gtk", ui_plugin::dir(env!("CARGO_TARGET_TMPDIR"))),
    };
    let result = Command::new("timeout")
        .args(["45", "python3", "-c", include_str!("tray_panel.py")])
        .args([desktop, env!("CARGO_BIN_EXE_tessera")])
        .env("TESSERA_UI", provider)
        .env("TESSERA_UI_PLUGIN_DIR", plugins)
        .env("TESSERA_LANG", "en")
        .status()
        .expect("run the native panel observer");
    if result.code() == Some(3) {
        test_env::unrun(
            name,
            "native panel observer",
            "see the missing evidence above",
        );
    } else {
        assert!(result.success(), "native panel observer: {result}");
    }
}

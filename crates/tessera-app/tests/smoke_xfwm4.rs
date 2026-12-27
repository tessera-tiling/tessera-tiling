// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the real `tessera` binary on a private X display with xfwm4 (`x11` live session). Every test is `#[ignore]`d and guarded by the live-session harness.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;

#[cfg(feature = "ui-plugins")]
#[path = "smoke_xfwm4/iced_handoff_live.rs"]
mod iced_handoff_live;

#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/mouse_resize_live.rs"]
mod mouse_resize_live;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/open_windows_x11_live.rs"]
mod open_windows_x11_live;
#[path = "smoke_xfwm4/xfwm4_drag_retile_live.rs"]
mod xfwm4_drag_retile_live;

#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/cli_debug_info_no_wm.rs"]
mod cli_debug_info_no_wm;

#[cfg(target_os = "linux")]
use common::test_env;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/cli_debug_spawn_live.rs"]
mod cli_debug_spawn_live;

#[path = "smoke_shared/tray_panel.rs"]
mod tray_panel;

#[test]
#[ignore = "requires the real Xfce panel"]
fn tray_panel_reads_the_realized_menu() {
    tray_panel::run("x11", "XFCE");
}

#[path = "smoke_shared/restore.rs"]
mod restore;
#[path = "smoke_shared/restore_linux.rs"]
mod restore_linux;
#[test]
#[ignore = "requires a private desktop"]
fn put_windows_back_live() {
    if !common::test_env::require_profile("put_windows_back_live", &["x11"]) {
        return;
    }
    restore_linux::run(&std::env::var("DISPLAY").unwrap(), "XFCE", || {});
}

#[path = "smoke_shared/windows_return.rs"]
mod windows_return;
#[test]
#[ignore = "requires a private two-monitor desktop"]
fn windows_return() {
    if !common::test_env::require_profile("windows_return", &["x11"]) {
        return;
    }
    let display = std::env::var("DISPLAY").unwrap();
    windows_return::exercise(&display, "XFCE", 1, || {});
}

#[path = "smoke_xfwm4/xfwm4_first_start_live.rs"]
mod xfwm4_first_start_live;

#[test]
#[ignore = "requires an isolated live two-monitor desktop"]
fn xfce_monitor_rule_live() {
    if tessera_app_test_support::test_env::require_profile("xfce_monitor_rule_live", &["x11"]) {
        tessera_app_test_support::monitor_rule_live::exercise();
    }
}

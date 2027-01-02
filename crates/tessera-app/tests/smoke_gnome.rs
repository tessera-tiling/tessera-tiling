// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the shipped GNOME Shell extension and the real `tessera` binary in a headless GNOME Wayland session (`gnome-wayland` live session; `wayland_maximized_live` also runs under `kwin-wayland`). Every test is `#[ignore]`d and guarded by the live-session harness.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[cfg(target_os = "linux")]
use tessera_app_test_support::harness::gnome_live as live_harness;

#[cfg(target_os = "linux")]
use tessera_backend_gnome::doubles::gnome_live;

#[path = "smoke_gnome/gnome_card_focus_live.rs"]
mod gnome_card_focus_live;
#[path = "smoke_gnome/gnome_drag_retile_live.rs"]
mod gnome_drag_retile_live;
#[cfg(target_os = "linux")]
#[path = "smoke_gnome/gnome_extension_live.rs"]
mod gnome_extension_live;
#[cfg(target_os = "linux")]
#[path = "smoke_gnome/gnome_first_start_live.rs"]
mod gnome_first_start_live;
#[path = "smoke_gnome/gnome_indicator_artwork_live.rs"]
mod gnome_indicator_artwork_live;
#[path = "smoke_gnome/gnome_integration_restart_live.rs"]
mod gnome_integration_restart_live;
#[path = "smoke_gnome/gnome_multi_output_live.rs"]
mod gnome_multi_output_live;
#[cfg(target_os = "linux")]
#[path = "smoke_gnome/gnome_preferences_degraded_live.rs"]
mod gnome_preferences_degraded_live;
#[cfg(target_os = "linux")]
#[path = "smoke_gnome/gnome_shell_death_live.rs"]
mod gnome_shell_death_live;
#[path = "smoke_gnome/gnome_signal_trace_live.rs"]
mod gnome_signal_trace_live;
#[path = "smoke_gnome/gnome_size_steps_live.rs"]
mod gnome_size_steps_live;
#[cfg(target_os = "linux")]
#[path = "smoke_gnome/gnome_surfaces_live.rs"]
mod gnome_surfaces_live;
#[path = "smoke_gnome/gnome_swap_offer_live.rs"]
mod gnome_swap_offer_live;
#[cfg(target_os = "linux")]
#[path = "smoke_gnome/gnome_tessera_live.rs"]
mod gnome_tessera_live;
#[cfg(target_os = "linux")]
#[path = "smoke_gnome/gnome_tessera_reconnect_live.rs"]
mod gnome_tessera_reconnect_live;
#[path = "smoke_gnome/gnome_tray_menu_live.rs"]
mod gnome_tray_menu_live;
#[cfg(target_os = "linux")]
#[path = "smoke_gnome/prefs_main_pane_live.rs"]
mod prefs_main_pane_live;
#[path = "smoke_gnome/wayland_maximized_live.rs"]
mod wayland_maximized_live;

#[cfg(target_os = "linux")]
#[path = "smoke_gnome/gnome_adwaita_integration.rs"]
mod gnome_adwaita_integration;
#[cfg(target_os = "linux")]
#[allow(unused_imports)]
use tessera_app_test_support::harness::adwaita as support;
#[cfg(target_os = "linux")]
#[allow(unused_imports)]
use tessera_app_test_support::harness::shell_control;

#[path = "smoke_shared/integration_restart.rs"]
mod integration_restart;
#[path = "support/integration_window.rs"]
mod integration_window;
#[path = "smoke_shared/tray_integration.rs"]
mod tray_integration;

#[test]
#[ignore = "requires a private GNOME session without the integration"]
fn tray_integration_install_live() {
    tray_integration::run("gnome-wayland", "GNOME");
}
#[path = "smoke_shared/restore.rs"]
mod restore;
#[path = "smoke_shared/restore_linux.rs"]
mod restore_linux;
#[test]
#[ignore = "requires a private desktop"]
fn put_windows_back_live() {
    if !common::test_env::require_profile("put_windows_back_live", &["gnome-wayland"]) {
        return;
    }
    restore_linux::run(&std::env::var("DISPLAY").unwrap(), "GNOME", || {});
}

#[path = "smoke_shared/windows_return.rs"]
mod windows_return;
#[test]
#[ignore = "requires a private two-monitor desktop"]
fn windows_return() {
    if !common::test_env::require_profile("windows_return", &["gnome-wayland"]) {
        return;
    }
    let display = std::env::var("DISPLAY").unwrap();
    windows_return::exercise(&display, "GNOME", 1, || {});
    windows_return::exercise(&display, "GNOME", 0, || {});
}

#[test]
#[ignore = "requires an isolated live two-monitor desktop"]
fn gnome_monitor_rule_live() {
    if tessera_app_test_support::test_env::require_profile(
        "gnome_monitor_rule_live",
        &["gnome-wayland"],
    ) {
        tessera_app_test_support::monitor_rule_live::exercise();
    }
}

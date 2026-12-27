// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the shipped KWin script and the real `tessera` binary in the `kwin-wayland` live session. Every test is `#[ignore]`d and guarded by the live-session harness.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[cfg(target_os = "linux")]
use tessera_app_test_support::harness::gnome_live as live_harness;

#[path = "smoke_kwin/kwin_drag_retile_live.rs"]
mod kwin_drag_retile_live;
#[path = "smoke_kwin/kwin_multi_output_live.rs"]
mod kwin_multi_output_live;
#[cfg(target_os = "linux")]
#[path = "smoke_kwin/kwin_script_absent_live.rs"]
mod kwin_script_absent_live;
#[path = "smoke_kwin/kwin_script_install_live.rs"]
mod kwin_script_install_live;
#[cfg(target_os = "linux")]
#[path = "smoke_kwin/kwin_tessera_log_live.rs"]
mod kwin_tessera_log_live;
#[cfg(target_os = "linux")]
#[path = "smoke_kwin/prefs_main_pane_live.rs"]
mod prefs_main_pane_live;

#[cfg(target_os = "linux")]
#[path = "smoke_kwin/cli_debug_info_kwin_verified.rs"]
mod cli_debug_info_kwin_verified;
#[cfg(target_os = "linux")]
#[path = "smoke_kwin/kwin_debug_windows.rs"]
mod kwin_debug_windows;
#[cfg(target_os = "linux")]
#[path = "smoke_kwin/platform_integrations.rs"]
mod platform_integrations;

#[path = "support/integration_window.rs"]
mod integration_window;
#[path = "smoke_shared/tray_integration.rs"]
mod tray_integration;

#[test]
#[ignore = "requires a private KDE session without the integration"]
fn tray_integration_install_live() {
    tray_integration::run("kwin-wayland", "KDE");
}

#[path = "smoke_shared/tray_panel.rs"]
mod tray_panel;

#[test]
#[ignore = "requires the real Plasma panel"]
fn tray_panel_reads_the_realized_menu() {
    tray_panel::run("kwin-wayland", "KDE");
}

#[path = "smoke_shared/restore.rs"]
mod restore;
#[path = "smoke_shared/restore_linux.rs"]
mod restore_linux;
#[test]
#[ignore = "requires a private desktop"]
fn put_windows_back_live() {
    if !common::test_env::require_profile("put_windows_back_live", &["kwin-wayland"]) {
        return;
    }
    restore_linux::run(
        &kwin_drag_retile_live::xwayland_display(),
        "KDE",
        kwin_drag_retile_live::reload_kwin_script,
    );
}

#[path = "smoke_shared/windows_return.rs"]
mod windows_return;
#[test]
#[ignore = "requires a private two-monitor desktop"]
fn windows_return() {
    if !common::test_env::require_profile("windows_return", &["kwin-wayland"]) {
        return;
    }
    let display = kwin_drag_retile_live::xwayland_display();
    windows_return::exercise(
        &display,
        "KDE",
        1,
        kwin_drag_retile_live::reload_kwin_script,
    );
}

/// Tessera was updated and the script of the user was not: windows are tiled and they return.
#[test]
#[ignore = "requires a private two-monitor desktop"]
fn windows_return_with_the_script_of_an_earlier_release() {
    let name = "windows_return_with_the_script_of_an_earlier_release";
    if !common::test_env::require_profile(name, &["kwin-wayland"]) {
        return;
    }
    let released = include_bytes!("../../tessera-backend-kwin/tests/released/main-protocol-7.js");
    let display = kwin_drag_retile_live::xwayland_display();
    windows_return::exercise(&display, "KDE", 1, || {
        kwin_drag_retile_live::load_kwin_script(Some(released));
    });
    kwin_drag_retile_live::reload_kwin_script();
}

#[path = "smoke_kwin/kwin_first_start_live.rs"]
mod kwin_first_start_live;

#[test]
#[ignore = "requires an isolated live two-monitor desktop"]
fn kde_monitor_rule_live() {
    if tessera_app_test_support::test_env::require_profile(
        "kde_monitor_rule_live",
        &["kwin-wayland"],
    ) {
        if std::env::var_os("TESSERA_KWIN_RULE_WORKSPACE_READY").is_some() {
            kwin_drag_retile_live::reload_kwin_script();
            tessera_app_test_support::monitor_rule_live::exercise_after_inventory(|snapshot| {
                snapshot.workspaces.len() >= 2
            });
        } else {
            let status = std::process::Command::new("python3")
                .args(["-c", include_str!("smoke_kwin/monitor_rule_workspace.py")])
                .arg(std::env::current_exe().expect("test executable"))
                .status()
                .expect("KDE workspace fixture");
            assert!(status.success(), "KDE workspace fixture: {status}");
        }
    }
}

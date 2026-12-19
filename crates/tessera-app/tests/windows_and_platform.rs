// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[cfg(target_os = "linux")]
#[allow(dead_code)]
mod service_manager_fake;

#[cfg(target_os = "linux")]
#[path = "windows_and_platform/autostart_integration.rs"]
mod autostart_integration;
#[path = "windows_and_platform/gui_exe.rs"]
mod gui_exe;
#[cfg(target_os = "linux")]
#[path = "windows_and_platform/platform_backend_selection.rs"]
mod platform_backend_selection;
#[path = "windows_and_platform/platform_relaunch.rs"]
mod platform_relaunch;
#[path = "windows_and_platform/platform_service_seam.rs"]
mod platform_service_seam;
#[cfg(target_os = "linux")]
#[path = "windows_and_platform/service_autostart.rs"]
mod service_autostart;
#[cfg(target_os = "linux")]
#[path = "windows_and_platform/service_error_mapping.rs"]
mod service_error_mapping;
#[cfg(target_os = "linux")]
#[path = "windows_and_platform/service_json.rs"]
mod service_json;
#[cfg(target_os = "linux")]
#[path = "windows_and_platform/service_status.rs"]
mod service_status;
#[cfg(target_os = "linux")]
#[path = "windows_and_platform/service_systemctl_quiet.rs"]
mod service_systemctl_quiet;
#[cfg(unix)]
#[path = "windows_and_platform/win_look_row.rs"]
mod win_look_row;
#[cfg(target_os = "linux")]
#[path = "windows_and_platform/windows_and_layouts_validation_parity.rs"]
mod windows_and_layouts_validation_parity;
#[path = "windows_and_platform/winui_runtime_stage.rs"]
mod winui_runtime_stage;
#[path = "windows_and_platform/xdg_config_path.rs"]
mod xdg_config_path;

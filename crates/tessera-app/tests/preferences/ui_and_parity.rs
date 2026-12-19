// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
use tessera_app_test_support::harness::running;
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;
#[cfg(target_os = "linux")]
use tessera_ui_linux_test_support::gtk as support;

#[path = "ui_and_parity/debug_report_and_capabilities_parity.rs"]
mod debug_report_and_capabilities_parity;
#[cfg(target_os = "linux")]
#[path = "ui_and_parity/hud_opaque_first_frame.rs"]
mod hud_opaque_first_frame;
#[path = "ui_and_parity/hud_place_wm.rs"]
mod hud_place_wm;
#[path = "ui_and_parity/hud_placement.rs"]
mod hud_placement;
#[path = "ui_and_parity/hud_window_count.rs"]
mod hud_window_count;
#[path = "ui_and_parity/layout_hud_thumbnail.rs"]
mod layout_hud_thumbnail;
#[path = "ui_and_parity/margins_and_workspaces_validation_parity.rs"]
mod margins_and_workspaces_validation_parity;
#[path = "ui_and_parity/mouse_and_general_validation_failures.rs"]
mod mouse_and_general_validation_failures;
#[path = "ui_and_parity/mouse_and_general_validation_parity.rs"]
mod mouse_and_general_validation_parity;
#[path = "ui_and_parity/mouse_preferences_events.rs"]
mod mouse_preferences_events;
#[path = "ui_and_parity/native_error_parity.rs"]
mod native_error_parity;
#[path = "ui_and_parity/permission_missing_by_backend.rs"]
mod permission_missing_by_backend;
#[path = "ui_and_parity/preference_rows_dispatch.rs"]
mod preference_rows_dispatch;
#[path = "ui_and_parity/reload_language.rs"]
mod reload_language;
#[path = "ui_and_parity/tray_layout_place.rs"]
mod tray_layout_place;
#[path = "ui_and_parity/tray_model.rs"]
mod tray_model;
#[path = "ui_and_parity/tray_reevaluate.rs"]
mod tray_reevaluate;
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[path = "ui_and_parity/ui_plugin_loader.rs"]
mod ui_plugin_loader;

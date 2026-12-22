// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[cfg(unix)]
#[path = "config/area_layout_per_monitor.rs"]
mod area_layout_per_monitor;
#[cfg(unix)]
#[path = "config/arrangement_saved.rs"]
mod arrangement_saved;
#[cfg(target_os = "linux")]
#[path = "config/config_diagnostic_localization.rs"]
mod config_diagnostic_localization;
#[cfg(unix)]
#[path = "config/config_discovery_regression.rs"]
mod config_discovery_regression;
#[path = "config/config_error_localization.rs"]
mod config_error_localization;
#[cfg(unix)]
#[path = "config/config_saved_unsynced.rs"]
mod config_saved_unsynced;
#[cfg(unix)]
#[path = "config/custom_layout_per_monitor.rs"]
mod custom_layout_per_monitor;
#[path = "config/custom_layout_restart.rs"]
mod custom_layout_restart;
#[cfg(target_os = "linux")]
#[path = "config/dual_look_edit_and_reject.rs"]
mod dual_look_edit_and_reject;
#[cfg(unix)]
#[path = "config/floating_area_at_start.rs"]
mod floating_area_at_start;
#[cfg(unix)]
#[path = "config/global_layout_sizes.rs"]
mod global_layout_sizes;
#[cfg(unix)]
#[path = "config/layout_detail_controls.rs"]
mod layout_detail_controls;
#[cfg(unix)]
#[path = "config/layout_under_pointer.rs"]
mod layout_under_pointer;
#[cfg(unix)]
#[path = "config/main_pane_preferences_persistence.rs"]
mod main_pane_preferences_persistence;
#[cfg(unix)]
#[path = "config/open_preferences_follow.rs"]
mod open_preferences_follow;
#[cfg(unix)]
#[path = "config/padding_per_monitor.rs"]
mod padding_per_monitor;
#[cfg(target_os = "linux")]
#[path = "config/preferences_external_config.rs"]
mod preferences_external_config;
#[cfg(target_os = "linux")]
#[path = "config/preferences_persistence_roundtrip.rs"]
mod preferences_persistence_roundtrip;
#[cfg(target_os = "linux")]
#[path = "config/preferences_stacking.rs"]
mod preferences_stacking;
#[cfg(target_os = "linux")]
#[path = "config/prefs_monitor_layout_scope.rs"]
mod prefs_monitor_layout_scope;
#[cfg(unix)]
#[path = "config/reset_layouts_reread.rs"]
mod reset_layouts_reread;
#[path = "config/resize_step.rs"]
mod resize_step;
#[cfg(target_os = "linux")]
#[path = "config/rule_enabled_switch.rs"]
mod rule_enabled_switch;
#[cfg(target_os = "linux")]
#[path = "config/rules_cache.rs"]
mod rules_cache;
#[cfg(unix)]
#[path = "config/saved_layout_matrix.rs"]
mod saved_layout_matrix;
#[cfg(unix)]
#[path = "config/window_limit_shortcut.rs"]
mod window_limit_shortcut;

// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[path = "config/area_layout_per_monitor.rs"]
mod area_layout_per_monitor;
#[path = "config/arrangement_saved.rs"]
mod arrangement_saved;
#[path = "config/config_diagnostic_localization.rs"]
mod config_diagnostic_localization;
#[path = "config/config_discovery_regression.rs"]
mod config_discovery_regression;
#[path = "config/config_error_localization.rs"]
mod config_error_localization;
#[path = "config/config_saved_unsynced.rs"]
mod config_saved_unsynced;
#[path = "config/custom_layout_per_monitor.rs"]
mod custom_layout_per_monitor;
#[path = "config/custom_layout_restart.rs"]
mod custom_layout_restart;
#[cfg(target_os = "linux")]
#[path = "config/dual_look_edit_and_reject.rs"]
mod dual_look_edit_and_reject;
#[path = "config/floating_area_at_start.rs"]
mod floating_area_at_start;
#[path = "config/global_layout_sizes.rs"]
mod global_layout_sizes;
#[path = "config/layout_detail_controls.rs"]
mod layout_detail_controls;
#[path = "config/layout_under_pointer.rs"]
mod layout_under_pointer;
#[path = "config/log_privacy.rs"]
mod log_privacy;
#[path = "config/main_pane_preferences_persistence.rs"]
mod main_pane_preferences_persistence;
#[path = "config/open_preferences_follow.rs"]
mod open_preferences_follow;
#[path = "config/padding_per_monitor.rs"]
mod padding_per_monitor;
#[path = "config/preferences_external_config.rs"]
mod preferences_external_config;
#[path = "config/preferences_persistence_roundtrip.rs"]
mod preferences_persistence_roundtrip;
#[path = "config/preferences_stacking.rs"]
mod preferences_stacking;
#[path = "config/prefs_monitor_layout_scope.rs"]
mod prefs_monitor_layout_scope;
#[path = "config/reset_layouts_reread.rs"]
mod reset_layouts_reread;
#[path = "config/resize_step.rs"]
mod resize_step;
#[path = "config/rule_enabled_switch.rs"]
mod rule_enabled_switch;
#[path = "config/rules_cache.rs"]
mod rules_cache;
#[path = "config/saved_layout_matrix.rs"]
mod saved_layout_matrix;
#[path = "config/window_limit_shortcut.rs"]
mod window_limit_shortcut;

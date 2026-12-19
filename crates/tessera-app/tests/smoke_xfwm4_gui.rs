// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Tier 4: the GTK and libadwaita suites (preferences widgets, UI parity, HUD, plugin loader) (`x11` live session). Its own binary: a failed GUI run leaves windows behind that
//! would break the other xfwm4 smokes of the same process.

#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[allow(unused_imports)]
#[cfg(target_os = "linux")]
use tessera_app_test_support::harness::adwaita as support;
#[cfg(target_os = "linux")]
use tessera_app_test_support::harness::gtk_loop;
#[cfg(target_os = "linux")]
use tessera_app_test_support::harness::x11;

#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/accent_swatch_click.rs"]
mod accent_swatch_click;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/cross_provider_ui_parity.rs"]
mod cross_provider_ui_parity;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/dual_look_edit_and_reject_live.rs"]
mod dual_look_edit_and_reject_live;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/hud_remap_smoke.rs"]
mod hud_remap_smoke;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/preferences_margins_toggle_widget.rs"]
mod preferences_margins_toggle_widget;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/preferences_stacking_live.rs"]
mod preferences_stacking_live;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/prefs_main_pane_live.rs"]
mod prefs_main_pane_live;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/prefs_monitor_layout_scope_live.rs"]
mod prefs_monitor_layout_scope_live;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/rules_retry_real_config.rs"]
mod rules_retry_real_config;
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;
#[cfg(target_os = "linux")]
#[path = "smoke_xfwm4/ui_plugin_loader_live.rs"]
mod ui_plugin_loader_live;

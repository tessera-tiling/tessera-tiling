// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[cfg(target_os = "linux")]
use tessera_app_test_support::harness::shell_control;
#[cfg(target_os = "linux")]
use tessera_backend_gnome::doubles::gnome_live;

#[path = "gnome/gnome_contracts.rs"]
mod gnome_contracts;
#[cfg(target_os = "linux")]
#[path = "gnome/gnome_debug_info.rs"]
mod gnome_debug_info;
#[cfg(target_os = "linux")]
#[path = "gnome/gnome_degraded_preferences.rs"]
mod gnome_degraded_preferences;
#[cfg(target_os = "linux")]
#[path = "gnome/gnome_extension.rs"]
mod gnome_extension;
#[cfg(target_os = "linux")]
#[path = "gnome/gnome_indicator_channel.rs"]
mod gnome_indicator_channel;
#[cfg(target_os = "linux")]
#[path = "gnome/gnome_integration.rs"]
mod gnome_integration;
#[cfg(target_os = "linux")]
#[path = "gnome/gnome_wiring.rs"]
mod gnome_wiring;

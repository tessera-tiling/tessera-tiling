// SPDX-License-Identifier: GPL-3.0-or-later
//! Hermetic macOS adapter behavior suites.

#[path = "common/mod.rs"]
mod common;

#[path = "ax_errors.rs"]
mod ax_errors;
#[path = "ax_window_kind.rs"]
mod ax_window_kind;
#[path = "backend_conformance.rs"]
mod backend_conformance;
#[path = "backend_id.rs"]
mod backend_id;
#[path = "macos_ax_events.rs"]
mod macos_ax_events;
#[path = "macos_ax_unreadable_apps.rs"]
mod macos_ax_unreadable_apps;
#[path = "macos_event_wake.rs"]
mod macos_event_wake;
#[path = "macos_hotkeys.rs"]
mod macos_hotkeys;
#[path = "macos_inventory_off_main.rs"]
mod macos_inventory_off_main;
#[path = "macos_rules_and_pick.rs"]
mod macos_rules_and_pick;
#[path = "probe_limits.rs"]
mod probe_limits;
#[path = "session_facets.rs"]
mod session_facets;
#[path = "session_inventory.rs"]
mod session_inventory;
#[path = "trust_cache.rs"]
mod trust_cache;

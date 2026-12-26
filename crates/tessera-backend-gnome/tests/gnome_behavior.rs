// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Hermetic GNOME adapter behavior: the client against scripted shells and sockets, and the shipped
//! `extension.js` under `node` against fake gi modules.

#[path = "support/mod.rs"]
mod support;
#[path = "support/test_env.rs"]
mod test_env;
#[path = "support/workspace_shell.rs"]
mod workspace_shell;

#[path = "gnome_connector.rs"]
mod gnome_connector;
#[path = "gnome_event_wake.rs"]
mod gnome_event_wake;
#[path = "gnome_geometry.rs"]
mod gnome_geometry;
#[path = "gnome_hotkeys.rs"]
mod gnome_hotkeys;
#[path = "gnome_indicator.rs"]
mod gnome_indicator;
#[path = "gnome_live_helper.rs"]
mod gnome_live_helper;
#[path = "gnome_reconnect.rs"]
mod gnome_reconnect;
#[path = "gnome_workspaces.rs"]
mod gnome_workspaces;
#[path = "ipc_decoding_gaps.rs"]
mod ipc_decoding_gaps;
#[path = "js_hotkeys.rs"]
mod js_hotkeys;
#[path = "js_indicator.rs"]
mod js_indicator;
#[path = "js_ops.rs"]
mod js_ops;
#[path = "js_released.rs"]
mod js_released;
#[path = "js_session.rs"]
mod js_session;
#[path = "state_ops_refusal.rs"]
mod state_ops_refusal;
#[path = "xwayland_display.rs"]
mod xwayland_display;

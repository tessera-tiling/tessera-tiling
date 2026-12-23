// SPDX-License-Identifier: GPL-3.0-or-later
//! Commands, focus, window rules and the session's response to its own operations, driven through the public session entry.

mod agent_undo;
mod commands_and_focus;
mod commands_dispatch;
mod control_jobs;
mod control_sessions;
mod events_native_drop;
mod every_shortcut;
mod extensions;
mod minimize_effect;
mod put_windows_back;
mod relaunch_keeps_tiles;
mod random_sessions;
mod reload_projection;
mod runtime_hud_controller;
mod window_decorations;
mod window_pick;

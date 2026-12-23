// SPDX-License-Identifier: GPL-3.0-or-later
//! Command dispatch, action resolution, reconciliation, error surface, layout index selection, and multi-output placement.
//!
//! One test binary; each submodule under `native_commands/` owns one subject.

#[path = "support/rects.rs"]
mod rects;

#[path = "support/seams.rs"]
mod seams;

#[path = "support/commands.rs"]
mod commands_support;

use commands_support::windows;

#[path = "native_commands/action_ids.rs"]
mod action_ids;
#[path = "native_commands/actions.rs"]
mod actions;
#[path = "native_commands/commands.rs"]
mod commands;
#[path = "native_commands/commands_custom_layout.rs"]
mod commands_custom_layout;
#[path = "native_commands/commands_focus_swap.rs"]
mod commands_focus_swap;
#[path = "native_commands/commands_layout_toggle.rs"]
mod commands_layout_toggle;
#[path = "native_commands/commands_screens_workspaces.rs"]
mod commands_screens_workspaces;
#[path = "native_commands/commands_sticky.rs"]
mod commands_sticky;
#[path = "native_commands/commands_throw.rs"]
mod commands_throw;
#[path = "native_commands/commands_tiling_control.rs"]
mod commands_tiling_control;
#[path = "native_commands/commands_toggles.rs"]
mod commands_toggles;
#[path = "native_commands/commands_window_limit.rs"]
mod commands_window_limit;
#[path = "native_commands/conciliation.rs"]
mod conciliation;
#[path = "native_commands/empty_output_id.rs"]
mod empty_output_id;
#[path = "native_commands/errors.rs"]
mod errors;
#[path = "native_commands/main_ratio.rs"]
mod main_ratio;
#[path = "native_commands/mcp_admission.rs"]
mod mcp_admission;
#[path = "native_commands/mcp_port_contract.rs"]
mod mcp_port_contract;
#[path = "native_commands/multi_display_placements.rs"]
mod multi_display_placements;
#[path = "native_commands/multi_monitor.rs"]
mod multi_monitor;
#[path = "native_commands/paused_navigation.rs"]
mod paused_navigation;
#[path = "native_commands/strut_reservation.rs"]
mod strut_reservation;

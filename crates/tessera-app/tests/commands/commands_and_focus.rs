// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[cfg(target_os = "linux")]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;

#[path = "commands_and_focus/command_error_localization.rs"]
mod command_error_localization;
#[path = "commands_and_focus/event_queue_overflow_and_resnapshot.rs"]
mod event_queue_overflow_and_resnapshot;
#[path = "commands_and_focus/focus_and_pointer_warp_parity.rs"]
mod focus_and_pointer_warp_parity;
#[path = "commands_and_focus/input_replay.rs"]
mod input_replay;
#[path = "commands_and_focus/lifecycle_shutdown_no_inventory.rs"]
mod lifecycle_shutdown_no_inventory;
#[path = "commands_and_focus/manual_command_while_suspended.rs"]
mod manual_command_while_suspended;
#[path = "commands_and_focus/new_windows_to_main_observation.rs"]
mod new_windows_to_main_observation;
#[path = "commands_and_focus/open_fullscreen_rule.rs"]
mod open_fullscreen_rule;
#[path = "commands_and_focus/open_windows_model.rs"]
mod open_windows_model;
#[path = "commands_and_focus/operation_trace.rs"]
mod operation_trace;
#[path = "commands_and_focus/partial_area_move.rs"]
mod partial_area_move;
#[path = "commands_and_focus/reconcile_structured_trace.rs"]
mod reconcile_structured_trace;
#[path = "commands_and_focus/session_invalidation.rs"]
mod session_invalidation;
#[path = "commands_and_focus/shortcut_diagnostics.rs"]
mod shortcut_diagnostics;
#[path = "commands_and_focus/shortcut_lifecycle_and_workspace_routing.rs"]
mod shortcut_lifecycle_and_workspace_routing;
#[cfg(target_os = "linux")]
#[path = "commands_and_focus/shortcut_parity.rs"]
mod shortcut_parity;
#[path = "commands_and_focus/shortcuts_section_validation_parity.rs"]
mod shortcuts_section_validation_parity;
#[path = "commands_and_focus/shutdown_refusal_logged_once.rs"]
mod shutdown_refusal_logged_once;
#[path = "commands_and_focus/shutdown_unsynced_warning.rs"]
mod shutdown_unsynced_warning;
#[cfg(unix)]
#[path = "commands_and_focus/signal_force_exit.rs"]
mod signal_force_exit;
#[path = "commands_and_focus/space_change_hud.rs"]
mod space_change_hud;
#[path = "commands_and_focus/startup.rs"]
mod startup;
#[path = "commands_and_focus/startup_language.rs"]
mod startup_language;
#[path = "commands_and_focus/tick_budget.rs"]
mod tick_budget;
#[path = "commands_and_focus/wake_step.rs"]
mod wake_step;
#[cfg(unix)]
#[path = "commands_and_focus/wakeup.rs"]
mod wakeup;
#[path = "commands_and_focus/window_lifecycle_and_floating_rules.rs"]
mod window_lifecycle_and_floating_rules;

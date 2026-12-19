// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(
    clippy::duplicate_mod,
    reason = "each area suite owns its copy of the shared support fixtures"
)]

#[path = "action_catalog.rs"]
mod action_catalog;
#[path = "command_gate.rs"]
mod command_gate;
#[path = "conciliation.rs"]
mod conciliation;
#[path = "footprint.rs"]
mod footprint;
#[path = "model.rs"]
mod model;
#[path = "native_commands.rs"]
mod native_commands;
#[path = "pointer.rs"]
mod pointer;
#[path = "r3_features.rs"]
mod r3_features;
#[path = "rules.rs"]
mod rules;
#[path = "saved_session.rs"]
mod saved_session;
#[path = "settle_verdict.rs"]
mod settle_verdict;
#[path = "shell_component.rs"]
mod shell_component;
#[path = "shortcut_keys.rs"]
mod shortcut_keys;
#[path = "sync.rs"]
mod sync;
#[path = "window_verdicts.rs"]
mod window_verdicts;
#[path = "workspace_registry.rs"]
mod workspace_registry;
#[path = "zoom_scratchpad_rules.rs"]
mod zoom_scratchpad_rules;

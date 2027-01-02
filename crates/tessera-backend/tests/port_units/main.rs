// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit-level behaviour of the backend port types, through the public API.

mod capabilities;
mod confirm;
mod edid_identity;
mod error;
#[path = "../event_gate_contract.rs"]
mod event_gate_contract;
mod event_sink;
mod events_drag;
mod events_queue;
mod limit_recheck;
mod operation;
mod output_storage_keys;
mod outputs;
mod physical_size;
mod queue;
mod rule_destination;
mod shortcuts;
mod shortcuts_behavior;
mod snapshot_cache;
mod snapshot_cache_behavior;

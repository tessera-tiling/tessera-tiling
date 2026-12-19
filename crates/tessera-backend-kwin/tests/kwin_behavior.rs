// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Facet answers over a fake script on a private bus and the Node harnesses of the shipped script.

#[path = "support/fake_script.rs"]
mod fake_script;
#[path = "support/node_script.rs"]
mod node_script;
#[path = "support/origin.rs"]
mod origin;
#[path = "support/test_env.rs"]
mod test_env;

#[path = "inspection_contract.rs"]
mod inspection_contract;
#[path = "kwin_event_wake.rs"]
mod kwin_event_wake;
#[path = "pointer_position.rs"]
mod pointer_position;
#[path = "script_contract.rs"]
mod script_contract;
#[path = "script_settle.rs"]
mod script_settle;
#[path = "state_ops_refusal.rs"]
mod state_ops_refusal;
#[path = "window_pick.rs"]
mod window_pick;
#[path = "workspace_enumeration.rs"]
mod workspace_enumeration;

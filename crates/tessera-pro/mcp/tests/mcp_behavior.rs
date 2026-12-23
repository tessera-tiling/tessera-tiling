// SPDX-License-Identifier: Elastic-2.0
//! Tier 3 MCP server, bridge, policy, resources, skills and schema behavior suites.

mod common;

#[path = "audit.rs"]
mod audit;
#[cfg(unix)]
#[path = "bridge.rs"]
mod bridge;
#[path = "command_parity.rs"]
mod command_parity;
#[cfg(unix)]
#[path = "ipc_security.rs"]
mod ipc_security;
#[cfg(windows)]
mod ipc_windows;
#[path = "list_outputs.rs"]
mod list_outputs;
#[path = "mutation_gates.rs"]
mod mutation_gates;
#[path = "policy.rs"]
mod policy;
#[path = "probe_metering.rs"]
mod probe_metering;
#[path = "rate_budget.rs"]
mod rate_budget;
#[path = "resource_busy.rs"]
mod resource_busy;
#[path = "resource_policy.rs"]
mod resource_policy;
#[path = "resources.rs"]
mod resources;
#[path = "server_protocol.rs"]
mod server_protocol;
#[path = "session_limits.rs"]
mod session_limits;
#[path = "skills_protocol.rs"]
mod skills_protocol;
#[path = "tools_schema.rs"]
mod tools_schema;

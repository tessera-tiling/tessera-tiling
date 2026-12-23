// SPDX-License-Identifier: Elastic-2.0
//! Embedded MCP server for Tessera. Protocol-only: it depends on
//! `tessera-core` and the daemon's control contract (`tessera-control`) and
//! nothing else in the workspace; the daemon implements its control port.
#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![deny(unsafe_code)]

pub mod agent_log;
#[cfg(any(unix, windows))]
pub mod bridge;
pub mod ipc;
pub mod policy;
pub mod port;
pub mod resources;
pub mod server;
pub mod skills;
pub mod tools;
/// MCP wire protocol version this server supports.
pub const PROTOCOL_VERSION: &str = "2025-06-18";

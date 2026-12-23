// SPDX-License-Identifier: Elastic-2.0
//! The MCP listener of the Pro build: the bridge to the session, the socket
//! listener and its connection audit, and the `tessera mcp` stdio bridge.

mod mcp_bridge;
#[cfg(unix)]
mod mcp_cli;
#[cfg(target_os = "linux")]
mod mcp_connection_audit;
mod mcp_listener;
mod mcp_tools;
#[cfg(unix)]
mod mcp_wire;

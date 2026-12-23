# crates/tessera-pro/features/tests/mcp

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `mcp` target: the bridge to the session, the socket listener, its audit and the `tessera mcp` stdio bridge.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; platform gates of the modules |
| `mcp_bridge.rs` | Shared part of the bridge tests: a change is `confirmed` only from observed state |
| `mcp_listener.rs` | Shared part of the listener tests over the real local socket (Unix) |
| `mcp_cli.rs` | The stdio bridge of `tessera mcp` (Unix) |
| `mcp_connection_audit.rs` | Each connection is audited with the peer pid (Linux) |
| `mcp_tools.rs` | The MCP tools offered in the preferences |
| `mcp_wire.rs` | MCP client that writes JSON-RPC lines to the socket (Unix) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `mcp_bridge/` | Bridge test groups (see `mcp_bridge/AGENTS.md`) |
| `mcp_listener/` | Listener test groups (see `mcp_listener/AGENTS.md`) |

## For AI Agents
- `cargo nextest run --locked -p tessera-pro --test mcp`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

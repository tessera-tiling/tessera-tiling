# crates/tessera-pro/features/src/mcp

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The MCP listener of the daemon on a Unix socket. The job bridge is in `../mcp.rs`.

## Key Files
| File | Description |
|---|---|
| `listener.rs` | The listener thread with its own Tokio runtime: one socket, a few connections, one shared bridge; each peer is checked with `verify_peer`, and dropping the host removes the socket |
| `listener/follower.rs` | The registry of live session-change subscribers and `McpFollower` |
| `port.rs` | `McpPort`: the listener of one session behind the listener port of the core |

## For AI Agents
- Do not run listener work on the GLib loop.
- `cargo nextest run --locked -p tessera-pro --test mcp`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

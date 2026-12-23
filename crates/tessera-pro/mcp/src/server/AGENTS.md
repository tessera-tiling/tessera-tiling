# crates/tessera-pro/tessera-mcp/src/server

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Submodules of `../server.rs`: running and auditing calls, and the per-connection transport.

## Key Files
| File | Description |
|---|---|
| `render.rs` | Runs tool and resource calls, turns port responses into MCP results and errors (JSON-RPC refusal mapping), and writes the audit line of each call. |
| `transport.rs` | Connection transport: frame cap, handshake and idle deadlines, and the loop that serves one peer. |

## For AI Agents

### Working In This Directory
Refusals map to `tessera_core::mcp::RejectCode` through `port::reject_text`. Every call leaves an audit event.

### Testing Requirements
`cargo nextest run --locked -p tessera-mcp --test server_protocol`, `--test audit`, `--test session_limits`, `--test policy`.

### Common Patterns
In-memory duplex streams carry raw JSON-RPC lines in tests (`tests/common/mod.rs`).

## Dependencies

### Internal
`tessera-core` through `../policy.rs` and `../port.rs`.

### External
`rmcp`, `tokio`, `tracing`, `serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

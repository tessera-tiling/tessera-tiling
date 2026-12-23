# crates/tessera-pro/features/tests/mcp/mcp_listener

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The MCP listener's lifecycle and wire behavior over the real local socket, display-free. Part of the `mcp` target (`../main.rs`).

## Key Files
| File | Description |
|---|---|
| `../mcp_listener.rs` | Parent module of these files. |
| `connections.rs, lifecycle.rs, pro.rs, queue.rs, rate_limit.rs` | Listener behavior groups (`pro.rs`: the listener with and without Pro access). |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-pro --test mcp -E 'test(/^mcp_listener::/)'` from the repository root.

## Dependencies

### Internal
`tessera_pro`, `tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

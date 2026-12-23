# crates/tessera-pro/features/tests/mcp/mcp_bridge

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The daemon side of the MCP control port: jobs run on the session, and a mutation is confirmed only from an observed backend snapshot. Part of the `mcp` target (`../main.rs`).

## Key Files
| File | Description |
|---|---|
| `../mcp_bridge.rs` | Parent module of these files. |
| `confirm.rs, effects.rs, jobs.rs, preflight.rs, reads.rs` | Bridge behavior groups. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-pro --test mcp -E 'test(/^mcp_bridge::/)'` from the repository root.

## Dependencies

### Internal
`tessera_pro`, `tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

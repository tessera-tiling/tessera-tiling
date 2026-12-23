# crates/tessera-app/tests/mcp/mcp

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
MCP tests around the core daemon: the daemon notifier. The `tessera mcp` bridge suite is in the Pro extension. Included by `tests/mcp/mcp.rs`.

## Key Files
| File | Description |
|---|---|
| `daemon_notifier.rs` | Daemon notifier. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and declare it in `../mcp.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test mcp mcp::`.

## Dependencies

### Internal
`tessera_app`, `tessera_app_test_support::harness` (imported as `common`), `tessera_i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-app/tests/mcp

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
MCP tests around the core daemon: the daemon notifier. The `tessera mcp` bridge suite is in the Pro extension. Included by `tests/mcp.rs`.

## Key Files
| File | Description |
|---|---|
| `daemon_notifier.rs` | Daemon notifier. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test mcp mcp::`; the smoke file: Window-opening tests run only under a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-app --test mcp mcp::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

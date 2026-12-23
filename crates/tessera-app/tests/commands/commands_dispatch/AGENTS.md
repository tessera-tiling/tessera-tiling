# crates/tessera-app/tests/commands/commands_dispatch

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Headless coverage of every core command and application mode with a recording fake backend registered through `BackendRegistry`. Included by `tests/commands/commands_dispatch.rs` (target `commands`).

## Key Files
| File | Description |
|---|---|
| `custom_layout_port.rs, output_layouts.rs, workspaces.rs, shortcuts.rs, startup_reload.rs` | Command groups. |
| `mcp_listener_port.rs` | The core build has no MCP listener and reports it as unsupported when asked for; an installed listener starts with the session and runs its control jobs on the loop. |
| `pro_gate.rs` | The Pro commands refuse unless the licence state is `Available`. |
| `unsaved_commands.rs` | Selecting the layout memory or the scope writes nothing to the file. |
| `window_sessions.rs` | A restored window session places windows already open and launches the missing ones, then reports the outcome. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands commands_dispatch::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

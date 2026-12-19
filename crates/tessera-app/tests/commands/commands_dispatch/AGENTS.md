# crates/tessera-app/tests/commands_dispatch

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Headless coverage of every core command and application mode with a recording fake backend registered through `BackendRegistry`. Own target (`main.rs`).

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root. |
| `custom_layout_port.rs, output_layouts.rs, workspaces.rs, shortcuts.rs, startup_reload.rs` | Command groups. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands commands_dispatch::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-app/tests/cli_debug

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Headless diagnostics CLI: argument grammar, rendering and the real binary. Own test target (`main.rs`).

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root. |
| `report.rs` | Report rendering tests. |
| `spawn.rs` | Runs the real `tessera` binary: debug subcommands, failure paths and logging. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test cli cli_debug::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

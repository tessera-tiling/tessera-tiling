# crates/tessera-app/tests/cli/cli_debug

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Headless diagnostics CLI: argument grammar, rendering and the real binary. Included by `tests/cli/cli_debug.rs` (target `cli`).

## Key Files
| File | Description |
|---|---|
| `report.rs` | Report rendering tests. |
| `spawn.rs` | Runs the real `tessera` binary: debug subcommands, failure paths and logging. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test cli cli_debug::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

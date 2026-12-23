# crates/tessera-app/tests/commands/window_decorations

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The `window-decorations` policy: with `hide-tiled` tiled windows lose their title bar and border, floating ones keep theirs, and a clean shutdown gives everything back. Included by `tests/commands/window_decorations.rs` (target `commands`).

## Key Files
| File | Description |
|---|---|
| `fake.rs, fixture.rs` | Fake adapter and fixture. |
| `deadlines.rs, hide_tiled.rs, minimized_fullscreen.rs, recovery.rs, retry.rs, settle.rs, shutdown.rs, window_types.rs` | Policy behavior groups. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands window_decorations::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

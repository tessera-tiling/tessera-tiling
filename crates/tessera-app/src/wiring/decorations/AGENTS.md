# crates/tessera-app/src/wiring/decorations

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The `window-decorations` policy glue. The adapter keeps the memento on the window; the policy here decides which change each window is owed and when it is asked again.

## Key Files
| File | Description |
|---|---|
| `policy.rs` | Which change each window is owed, and when it is asked again. |
| `apply.rs` | Carrying the policy out: the changes a flush asks the adapter for. |
| `restore.rs` | Giving the decorations back at exit. |
| `state.rs` | What the policy knows of one window. |
| `tests.rs` | Unit tests. |

## For AI Agents

### Working In This Directory
- Decorations are given back at a clean shutdown and when `hide-tiled` is turned off; keep `restore.rs` in step with any new change kind.
- The hide-tiled verdict is a charter known deviation; add no further policy.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::decorations`; `cargo nextest run --locked -p tessera-app --test commands window_decorations::`.

## Dependencies

### Internal
`tessera_backend`, `tessera_core`, `tessera_i18n`, `super` (the session).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-ui/src/preferences/window_controller

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The handlers of the Preferences window state machine (`../window_controller.rs`) and its unit tests.

## Key Files
| File | Description |
|---|---|
| `dispatch.rs`, `lifecycle.rs`, `actions.rs`, `timers.rs` | `impl WindowController` handlers: input routing, open/navigate/close, edits and requests, toast timers |
| `tests.rs` | Tests of `WindowInput` handling and the `WindowCommand`s sent to a `WindowHost` |
| `history.rs` | Undo history of the window: only values that the session confirmed, one write at a time |
| `history/workspaces.rs` | Compares workspace layouts with the latest complete model for Undo |
| `restore.rs` | Restores defaults through the same read as Undo |
| `values.rs` | Which part of a snapshot a change owns, with its read and its write |

## For AI Agents

### Working In This Directory
`../window_controller.rs` declares these modules; only the tests are under `#[cfg(test)]`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --lib preferences::window_controller`.

## Dependencies

### Internal
`super`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

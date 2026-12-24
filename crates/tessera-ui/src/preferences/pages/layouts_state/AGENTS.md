# crates/tessera-ui/src/preferences/pages/layouts_state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Handlers of `LayoutsPageState` (`../layouts_state.rs`).

## Key Files
| File | Description |
|---|---|
| `moves.rs` | Moving a layout of the cycle: by the Move menu, a drop or Alt plus an arrow |
| `cycle.rs` | A layout added to the cycle or put in use, and what the page does once the session answered |
| `answers.rs` | A change the page asks the session for, and what the answer does to the control that asked |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_b) and test(/^pages_layouts_state::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

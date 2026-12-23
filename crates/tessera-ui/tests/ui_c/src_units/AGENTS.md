# crates/tessera-ui/tests/ui_c/src_units

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Behaviour of the crate's modules through its public API, split out of `src/`. The directory is the module `src_units` of the test target `ui_c`.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Declares the modules below. |
| `accent.rs` | Accent code, the painted user accent and its legibility, and the swatch. |
| `hud_timeline.rs` | HUD fade in, hold and hide, reduced motion and card painting. |
| `hud_timeline_driver.rs` | HUD driver with fake timers: fade in, auto hide and cancelled stale timers. |
| `layout_cycle_rest.rs` | Layout cycle edits: saved, kept across a refresh, or refused with a reason. |
| `preferences_rules_row.rs` | Rules page state: rule groups and the order of moves. |
| `preferences_sections.rs` | Shortcuts pane model: base ticks, filter, search and announcement. |
| `toolkit_paint.rs` | Painter operations for miniatures, monitor topology, diagrams and thumbnails. |

## For AI Agents
`cargo nextest run --locked -p tessera-ui -E 'binary(=ui_c) and test(/^src_units::/)'`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

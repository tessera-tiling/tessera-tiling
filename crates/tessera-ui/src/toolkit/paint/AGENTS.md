# crates/tessera-ui/src/toolkit/paint

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Toolkit-free painting of drawn content (`../paint.rs`).

## Key Files
| File | Description |
|---|---|
| `primitives.rs` | `RectF`, `PointF`, `Rgba` and the `VectorPainter` contract |
| `previews.rs` | Window plans, badges, cells, screens, layout and area previews, HUD card and menu thumbnail |
| `diagrams.rs` | Spacing highlight, monitor topology and mouse diagrams |
| `display_list.rs` | `DrawOp` and `DisplayListPainter`, which records and replays paint calls |

## For AI Agents
- Paint only through `VectorPainter`; a provider implements it with its native drawing API.
- Tests: `cargo nextest run --locked -p tessera-ui --all-features`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

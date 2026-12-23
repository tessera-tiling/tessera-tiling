# crates/tessera-ui/src/toolkit/layout/solver

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `Solver` methods behind `solve` (`../solver.rs`).

## Key Files
| File | Description |
|---|---|
| `spacing.rs` | Visibility, axis, alignment, padding, gaps and extent of a node |
| `sizes.rs` | Sizes of flowed children and how a line shares its space |
| `content.rs` | Margins, width caps, minimum and natural content, chrome |
| `lines.rs` | Flowing children into lines, stacked lines, blocks and shared rows |
| `place.rs` | Placing children: flows, centering and overlays |
| `titles.rs` | Titled rows: title line, band, width and the description split |

## For AI Agents
- The solver is pure: native values come from the `TranslationTable`, control sizes from the measure function.
- Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_a) and test(/^toolkit_layout::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

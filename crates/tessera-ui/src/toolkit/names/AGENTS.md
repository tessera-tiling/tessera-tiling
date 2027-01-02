# crates/tessera-ui/src/toolkit/names

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The closed sets of semantic names (`../names.rs`).

## Key Files
| File | Description |
|---|---|
| `color.rs` | `Color`, color specs and mixes, `ColorScheme`, palettes and tints |
| `spacing.rs` | `Spacing` and `ControlSize` |
| `text.rs` | `Text` styles, declared and drawn |
| `measure.rs` | `Measure`: the sizes, limits and durations a layout needs a native value for, and the axis of each |

## For AI Agents
- A new `Color` also goes in `Color::ALL` and in every provider table.
- Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^toolkit_names::/)) or (binary(=ui_c) and test(/^color_roles::/))'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

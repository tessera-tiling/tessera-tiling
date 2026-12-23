# crates/tessera-core/tests/layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Layout family behaviour: constraints, ceilings, main/secondary pane splits, column layouts and floating/BSP/maximized.

## Key Files
| File | Description |
|---|---|
| `common.rs` | Fixtures shared by the modules. |
| `every_layout.rs`, `constraints.rs`, `ceilings.rs` | Behaviour across all layouts, size constraints, ceilings. |
| `main_pane_splits.rs`, `columns.rs`, `floating_bsp_maximized.rs` | Pane splits and layout families. |
| `adaptive_columns.rs`, `centered.rs`, `suggest.rs` | The `adaptive-columns` and `centered` layouts, and output shape classes with the layout suggested for each. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_geometry` (this directory is module `layouts` of that target, declared in `tests/layouts.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/layouts.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-core/tests/resize

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Pointer-drag resizes: BSP split position, line weights, main-pane ratio recommendation and size limits.

## Key Files
| File | Description |
|---|---|
| `bsp_resize.rs` | A drag on an internal BSP edge moves only the split that owns it. |
| `layout_weights.rs` | Drags on four-column, grid, column and row layouts. |
| `resize_ratio_recommendation.rs` | Mouse resizes feed a main-pane ratio recommendation. |
| `size_limits.rs` | A drag beside a window with a fixed width. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_geometry` (this directory is module `resize` of that target, declared in `tests/resize.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/resize.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-core/src/layout

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The tiling layouts. Frames are in screen-root logical coordinates and derive from an already-discovered work area; split boundaries use cumulative rounding so panes cover the area without gaps or overlaps.

## Key Files
| File | Description |
|---|---|
| `compute.rs` | `compute_layout`, `compute_layout_with_floors`, `compute_layout_with_bsp_tree`, `LayoutRequest`. |
| `id.rs` | `LayoutId`, `LayoutMeta`, `LAYOUT_META`. |
| `types.rs` | `WindowId`, `WindowTile`, `Placement`, `LayoutOptions`, `ScreenPadding`, `WindowFrameMargins`, `SmartGapsMode`, `WindowMinimumSize`. |
| `bsp.rs` | Stateful BSP tree and the BSP projection of the stateless layout. |
| `suggest.rs` | `OutputClass`, `classify_output`, `suggest_layout`: output shape class from the logical frame and reported physical size, and the layout each class suggests. |
| `split.rs`, `margins.rs`, `weights.rs` | Shared splitting primitives, margins, line weights. |
| `tall.rs`, `tall_right.rs`, `wide.rs`, `two_pane.rs`, `column.rs`, `row.rs`, `grid.rs`, `three_column.rs`, `four_column.rs`, `widescreen_tall.rs` | One layout algorithm each. |
| `adaptive_columns.rs` | `adaptive-columns`: as many columns as the output width holds at the minimum column width in millimetres. |
| `centered.rs` | `centered`: a lone window centered within a share of the width; two or more windows as `middle-wide`. |

## For AI Agents

### Working In This Directory
- A new layout adds a file here, a `LayoutId` variant and a `LAYOUT_META` entry; the charter notes these tables repeat entries.
- Never assume the output origin is `(0, 0)`. Invalid ratios, non-positive sizes and empty output lists return typed errors.

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_geometry` (`layout`, `layouts`, `native_layout`, `overflow`, `resize` modules).

## Dependencies

### Internal
`crate::geometry`, `crate::model`.

### External
`strum`, `serde`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

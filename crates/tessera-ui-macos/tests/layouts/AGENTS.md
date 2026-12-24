# crates/tessera-ui-macos/tests/layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Layouts page.

## Key Files
| File | Description |
|---|---|
| `count_live.rs` | Case `count_live` of `native_loop`: the number of main windows under real events, over a real session with two fake windows |
| `layouts_cycle_drag.rs` | A cycle row dragged onto another shows the drop line, clears it when the drag ends elsewhere, and moves its layout to that place on a drop. |
| `layouts_cycle_row_cjk.rs` | In-use tag never covers the layout name in Japanese. |
| `layouts_cycle_row_columns.rs` | A long in-use line leaves every row its grip, picture and name in one column across the list. |
| `layouts_frames_solve.rs` | Frames match the core's `solve`. |
| `layouts_matrix_popups.rs` | Per-monitor pop-ups keep the width of their longest item. |
| `preview_plan.rs` | The preview follows the plan's clock. |
| `layouts_detail_press.rs` | Each control of the layout card sends its change, and the card shows the value the session then has. |
| `layouts_detail_click.rs` | A real click on an arrow or a slider of the layout card reaches it, and a typed number counts after Return and after the box is left. |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`.

### Testing Requirements
Target: `native_views` (`tests/native_views.rs`, `harness = false`, `test = false`). Run one case: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact` (macOS, logged-in GUI session; Accessibility runs under the `app.tesseratiling.Smoke` bundle).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

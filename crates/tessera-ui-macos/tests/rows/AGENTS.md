# crates/tessera-ui-macos/tests/rows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Row behavior.

## Key Files
| File | Description |
|---|---|
| `row_text_gives_way.rs` | The title of a row too short for its words wraps; its controls stay whole, also on a line that wraps. |
| `row_update.rs` | A new value changes only its own row. |
| `rows_conform.rs` | AppKit rows against the shared rows-actions table. Own target `rows_conform`. |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos --test rows_conform`; `row_update.rs` and `row_text_gives_way.rs` are cases of `native_views` (`tests/native_views.rs`, `harness = false`, `test = false`).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-ui-macos/tests/sidebar

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Preferences sidebar.

## Key Files
| File | Description |
|---|---|
| `sidebar_language_switch.rs` | Follows a language picked inside the window. |
| `sidebar_selected_line.rs, sidebar_selection_fits.rs` | Selected row label stays inside the pill. |
| `sidebar_nav_badge.rs` | The conflict count is a filled warn pill at the end of its row. |
| `sidebar_separator_width.rs` | The line before the last group runs across its row; opens no window. |
| `sidebar_single_line.rs` | Every row is one line in every locale. |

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

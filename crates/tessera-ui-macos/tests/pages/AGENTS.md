# crates/tessera-ui-macos/tests/pages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Per-page checks of the Preferences window.

## Key Files
| File | Description |
|---|---|
| `chips_wrap.rs, choice_width_from_core.rs, fold_header_from_core.rs` | Chips, choice width and fold header follow the node. |
| `contributed_page.rs` | A page an extension contributes: mounting, refused text, folder sheet, re-reading and the failed-save band. |
| `preferences_new_pages.rs` | Redesigned pages at the minimum width in the longest locales. |
| `preferences_pages_about.rs, preferences_pages_application.rs, preferences_pages_areas.rs, preferences_pages_layouts.rs, preferences_pages_mouse.rs, preferences_pages_rules.rs, preferences_pages_search.rs, preferences_pages_spacing.rs` | One file per page or the sidebar search. |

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

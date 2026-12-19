# crates/tessera-ui-macos/tests/shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Shortcuts page.

## Key Files
| File | Description |
|---|---|
| `preferences_shortcuts_focus.rs` | Focus behavior. |
| `preferences_shortcuts_page.rs, preferences_shortcuts_page_support.rs` | The page realized from the core's tree. |
| `recorder_draws_node.rs` | The recorder draws what its node declares. |
| `shortcut_chip_ax.rs` | A combination is one accessibility element. |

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

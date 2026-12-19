# crates/tessera-ui-macos/tests/rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Rules page and the rule editor.

## Key Files
| File | Description |
|---|---|
| `preferences_rule_editor_focus.rs` | Editor growth, shared rows, focus and toasts. |
| `preferences_rule_editor_sheet.rs, preferences_rule_editor_sheet_support.rs, preferences_rules_sheet.rs` | The editor is always a sheet of the Preferences window. |
| `prefs_rules_window_pick.rs` | Pop-ups listing open windows. |
| `rule_editor_save.rs` | The rule edit the sheet drives, without AppKit. Own target `rule_editor_save`. |
| `rules_looks.rs` | Looks declared by the tree are drawn. |
| `rules_verdict_fits.rs` | The tester verdict fits. |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos --test rule_editor_save`; the others are cases of `native_views` (`tests/native_views.rs`, `harness = false`, `test = false`).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

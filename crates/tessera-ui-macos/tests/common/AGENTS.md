# crates/tessera-ui-macos/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Helpers shared by the native test targets.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | A run-loop turn, the case runner glue and `grant(&adapter)`, which installs a fixed granted Accessibility probe. |
| `new_pages.rs` | One `Session` per case for the new pages. |
| `narrow_form.rs` | Model every page is built from for the narrow-window tests. |
| `sheet_windows.rs` | Finding views and listing sheets for rule-editor and Agents tests. |

## For AI Agents

### Working In This Directory
These modules are `mod`-ed by `native_views`, `native_loop` and `provider_core_values`; keep them free of test cases. Call `grant` rather than the real `AXIsProcessTrusted`.

### Testing Requirements
Exercised by every native test target. See `tests/AGENTS.md`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-macos`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

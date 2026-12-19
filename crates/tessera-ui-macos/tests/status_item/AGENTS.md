# crates/tessera-ui-macos/tests/status_item

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The status item and tray menu.

## Key Files
| File | Description |
|---|---|
| `menu_accelerator.rs` | Shortcut hints from the tree. |
| `menubar_parity.rs` | Menu-bar menu with layout list. |
| `native_failure_text.rs` | Refused `NSPasteboard` write and failed `CFFileDescriptorCreate` reach the caller as errors (injects the failures through the fault port, `AppKitRuntimeAdapter::with_faults`). |
| `native_status_item.rs, native_status_item_backends.rs, native_status_item_runner.rs, native_status_item_support.rs` | Real `NSStatusItem` menu behavior inside a live `NSApplication` loop. |
| `wake_trigger.rs` | A wake trigger posted from another thread runs the callback on the main thread. |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`.

### Testing Requirements
Cases are split: `menu_accelerator`, `menubar_parity`, `native_failure_text` in `native_views` (`tests/native_views.rs`, `harness = false`, `test = false`); `native_status_item`, `native_status_item_backends`, `wake_trigger` in `native_loop` (`tests/native_loop.rs`, `harness = false`, `test = false`) (`--test native_loop`).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

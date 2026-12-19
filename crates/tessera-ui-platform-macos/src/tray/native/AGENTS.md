# crates/tessera-ui-platform-macos/src/tray/native

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Inspection ports for the native status item: the live item and the tracking state. The reads on the item live in `tessera_ui_test_support::macos::status_item`.

## Key Files
| File | Description |
|---|---|
| `inspect.rs` | `NativeStatusBarBackend::status_item` and `is_tracking`, for the native runner `tests/status_item/native_status_item.rs` of `tessera-ui-macos`. |

## For AI Agents

### Working In This Directory
- Inspection ports only: production code never needs them. Read-back belongs to tests; the tray itself never reads a native control to learn state.

### Testing Requirements
Run from `tessera-ui-macos` (Tier 4), only in a logged-in session and under the macOS Accessibility rule of the root `AGENTS.md`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

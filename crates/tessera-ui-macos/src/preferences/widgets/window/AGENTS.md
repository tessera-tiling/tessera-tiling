# crates/tessera-ui-macos/src/preferences/widgets/window

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Support for `widgets/window.rs`.

## Key Files
| File | Description |
|---|---|
| `dialog.rs` | Content view of a dialog: Escape and Return handling, and a height that follows the content. |
| `open.rs` | Opening a dialog over its parent: the anchored footer and the buttons on one line. |
| `split.rs` | `Window::split`: the sidebar and the detail column. |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. Escape is decided by the core; the view only forwards the neutral event.

### Testing Requirements
Native cases `tests/escape/preferences_escape.rs` and `tests/dialogs/preferences_dialogs.rs` via `native_views`.

## Dependencies

### Internal
`tessera-ui`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-ui-macos/examples/status_menu_preview

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Photographs the real status menu: the menu the core builds for the tray, as AppKit draws it open. It publishes the model the tests use, opens the menu with the keyboard a user would, and captures it.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Entry point; a no-op off macOS. |
| `imp.rs` | Builds the tray model, opens the menu and captures it, or reports the tray, menu and notice states to the parity gate (`TESSERA_PREVIEW_EVIDENCE`). |

## For AI Agents

### Working In This Directory
The preview decides no row, text or order; the core does. Run it only in a logged-in macOS session.

### Testing Requirements
No tests. Build check: `cargo build -p tessera-ui-macos --example status_menu_preview --target aarch64-apple-darwin`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-macos`, `tessera-ui-platform-macos`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

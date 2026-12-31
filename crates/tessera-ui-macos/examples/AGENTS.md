# crates/tessera-ui-macos/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Manual preview programs for the AppKit provider. Each example is a no-op off macOS so `cargo build --workspace --all-targets` stays green on Linux.

## Key Files
| File | Description |
|---|---|
| `permission_preview.rs` | Renders the Accessibility permissions page to PNGs in both appearances without showing a window or reaching the system prompt. |
| `status_menu_preview/main.rs` | Entry point; a no-op off macOS. |
| `status_menu_preview/late.rs` | Waits, with a limit, for a submenu that opens some time after its key. |
| `status_menu_preview/imp.rs` | Builds the tray model, opens the menu and captures it, or reports the tray, menu and notice states to the parity gate (`TESSERA_PREVIEW_EVIDENCE`). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `preferences_preview/` | Read-only preview of the real Preferences window, its dump and capture tooling (see `preferences_preview/AGENTS.md`) |
| `status_menu_preview/` | Photographs the real status menu: the menu the core builds for the tray, as AppKit draws it open. It publishes the model the tests use, opens the menu with the keyboard a user would, and captures it |

## For AI Agents

### Working In This Directory
- Examples are preview harnesses, not product code. They decide no row, text or order; they publish models the tests use. Any run that needs Accessibility uses the `app.tesseratiling.Smoke` bundle (`bundle-test-app.sh`), never a bare example binary. Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`.
- `status_menu_preview/`: The preview decides no row, text or order; the core does. Run it only in a logged-in macOS session. Tests: `cargo build -p tessera-ui-macos --example status_menu_preview --target aarch64-apple-darwin`.

### Testing Requirements
Examples are built by `cargo build -p tessera-ui-macos --examples --target aarch64-apple-darwin`; they have no assertions of their own.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-macos`, `tessera-ui-platform-macos`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

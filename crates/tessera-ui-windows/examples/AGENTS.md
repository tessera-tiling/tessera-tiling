# crates/tessera-ui-windows/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Preview binaries that produce real Windows UI for screen capture. They are fixtures for evidence, not part of the shipped application.

## Key Files
| File | Description |
|---|---|
| `preferences_preview.rs` | Opens the real Preferences window on one page with sample data and accepts every edit; page comes from the first argument or `TESSERA_PREVIEW_PAGE`, language from `TESSERA_LANG` (default `pt-BR`). |
| `notification_preview.rs` | Posts the layout notice through the notification-area icon and stays alive until the file named by `TESSERA_PREVIEW_DONE` appears. |
| `tray_preview.rs` | Shows the real tray icon with its menu, or the real layout notice (`TESSERA_PREVIEW_STATE`), for the parity capture to read through UI Automation. |

## For AI Agents

### Working In This Directory
- A preview posts or draws only what the application itself posts or draws; it must not add values the core does not declare.
- Previews read environment variables by design (test/preview harnesses are exempt from the root rule on `std::env`); production code in `src/` must not.

### Testing Requirements
Build check: `cargo check -p tessera-ui-windows --examples` (the examples are Windows-oriented; cross check with `cross check --target x86_64-pc-windows-msvc -p tessera-ui-windows`).

## Dependencies

### Internal
`tessera-ui-windows`, `tessera-core`, `tessera-i18n`, `tessera-ui`, `tessera-ui-platform-windows`, `tessera-settings`, `tessera-ui-test-support`. Bodies are `#[cfg(windows)]`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

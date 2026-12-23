# crates/tessera-pro/preview/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Each file compiles the public preview of one provider through `#[path]` and runs it with `tessera_pro_preview::for_capture()`. On other systems `main` does nothing.

## Key Files
| File | Description |
|---|---|
| `gtk_preferences_preview.rs` | Plain GTK preview from `tessera-ui-gtk-toolkit`, Linux only. |
| `adwaita_preferences_preview.rs` | libadwaita preview from `tessera-ui-adwaita`, Linux only. |
| `qt_preferences_preview.rs` | Qt preview from `tessera-ui-qt`, Linux with Qt 6 only. |
| `macos_preferences_preview.rs` | AppKit preview from `dump.rs` and `imp.rs` of `tessera-ui-macos`, macOS only. |
| `winui_preferences_preview.rs` | WinUI 3 preview from `tessera-ui-windows`, Windows only. |

## For AI Agents
- Change preview behaviour in the provider crate's example, not here.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

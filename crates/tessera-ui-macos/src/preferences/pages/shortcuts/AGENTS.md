# crates/tessera-ui-macos/src/preferences/pages/shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Shortcuts page and its key grammar.

## Key Files
| File | Description |
|---|---|
| `page.rs` | Page realized from `tessera_ui::preferences::pages::shortcuts`: search, filter chips, a recorder per command, conflicts, base combinations. |
| `keys.rs` | Table mapping AppKit key codes into `ChordKey`. |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. A key press becomes a combination in GTK syntax (`<Alt><Shift>space`), the form `PreferencesChange::SetShortcut` carries.

### Testing Requirements
The key grammar is tested on every host in `tests/src_units/shortcuts.rs` (`chord_key`, `KEYS`, `app_menu_chord` are public). Native cases in `tests/shortcuts/` and `tests/narrow/preferences_narrow_shortcuts.rs` via `native_views`.

## Dependencies

### Internal
`tessera-ui`, `tessera-settings`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

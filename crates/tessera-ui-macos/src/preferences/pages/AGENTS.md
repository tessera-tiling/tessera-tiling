# crates/tessera-ui-macos/src/preferences/pages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
What the window keeps of the Preferences pages: the search index and the recorder's key grammar. The pages themselves (state, requests, effects) are in `tessera_ui::preferences::pages`.

## Key Files
| File | Description |
|---|---|
| `../pages.rs` | `search_index`: the search hits the window offers; declares `shortcuts`. |
| `shortcuts.rs` | Key grammar of the Shortcuts recorder: a key press becomes a combination in GTK syntax; `app_menu_chord` tells the main-menu combinations. |
| `shortcuts/keys.rs` | Table mapping AppKit key codes into `ChordKey`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `shortcuts/` | The key table of the Shortcuts recorder; `shortcuts.rs` holds the grammar that uses it |

## For AI Agents

### Working In This Directory
- Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. New page logic belongs in `tessera-ui`.
- `shortcuts/`: A key press becomes a combination in GTK syntax (`<Alt><Shift>space`), the form `PreferencesChange::SetShortcut` carries. Tests: The key grammar is tested on every host in `tests/src_units/shortcuts.rs` (`chord_key`, `KEYS`, `app_menu_chord` are public). Native cases in `tests/shortcuts/` and `tests/narrow/preferences_narrow_shortcuts.rs` via `native_views`.

### Testing Requirements
Native cases in `tests/pages/`, `tests/parity/`, `tests/rules/`, `tests/areas/`, `tests/layouts/` via `native_views`.

## Dependencies

### Internal
`tessera-ui`, `tessera-i18n`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

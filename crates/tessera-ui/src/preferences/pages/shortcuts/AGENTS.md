# crates/tessera-ui/src/preferences/pages/shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Shortcuts page helpers: anchors that searches and native controls answer to, key caps of a combination, and the page state.

## Key Files
| File | Description |
|---|---|
| `anchors.rs` | `SEARCH_ANCHOR`, `BASES_ANCHOR`, `SHORTCUT_PREFIX` |
| `state.rs` | `ShortcutsPageState` (`ShortcutsState`, `ShortcutsSnapshot`, `ReservedChord` are in `crate::view_model`) |
| `state/` | `ShortcutsPageState` handlers: `events.rs`, `speech.rs`, `bases.rs`, `search.rs` |
| `rows.rs`, `bases.rs` | Parts of the Shortcuts page tree (`../shortcuts.rs`): command rows and the base combinations fold |

## Subdirectories
| Directory | Purpose |
|---|---|
| `state/` | Handlers of `ShortcutsPageState` (see `state/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The page tree is `../shortcuts.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^pages_shortcuts::/)) or (binary(=ui_a) and test(/^pages_shortcuts_state::/)) or (binary(=ui_b) and test(/^pages_shortcuts_announce::/)) or (binary(=ui_a) and test(/^shortcuts_chord::/))'`.

## Dependencies

### Internal
`crate::preferences::shortcuts`, `crate::toolkit`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

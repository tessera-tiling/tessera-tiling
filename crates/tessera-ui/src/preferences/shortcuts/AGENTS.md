# crates/tessera-ui/src/preferences/shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The chord grammar of the shortcut recorder and the key caps of a combination, defined once for every provider.

## Key Files
| File | Description |
|---|---|
| `chord.rs` | `ChordKey`, `ChordMods`, `RecordedChord` |
| `keycaps.rs` | `keycap_titles`, `keycap_titles_on`, `modifier_label`, `base_key_text`: the core splits a combination so a library splits nothing; re-exported by `../pages/shortcuts.rs` |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The editable rows are in `../shortcuts.rs`; the page tree in `../pages/shortcuts.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^shortcuts_chord::/)) or (binary(=ui_b) and test(/^core_recorder_escape::/))'`.

## Dependencies

### Internal
`tessera-core::actions::keys`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

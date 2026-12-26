# crates/tessera-ui/src/preferences/sections

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The promises each Preferences section makes, as plain data: where each adjustment lands, which mouse controls the backend proves, and the shortcut rows.

## Key Files
| File | Description |
|---|---|
| `destinations.rs` | `AdjustmentDestination` (file, session or unavailable), summaries and section headers |
| `mouse.rs` | `MouseControlAvailability`, `MouseControlDescription` |
| `shortcuts.rs` | `ShortcutRowDescription`, `ShortcutFilter`, `filter_shortcuts` |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The section table itself lives in `../navigation/`; do not duplicate it here.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^preferences_sections::/)) or (binary(=ui_d) and test(/^mouse_controls_unreachable::/)) or (binary(=ui_c) and test(/^shortcut_subject::/))'`.

## Dependencies

### Internal
`crate::preferences`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

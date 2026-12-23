# crates/tessera-ui/src/preferences/pages/dialogs

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
State of the secondary surfaces of the Preferences window: at most one question, sheet or form dialog is open, and this tracks which one and its tree.

## Key Files
| File | Description |
|---|---|
| `state.rs` | `DialogRequest`, `DialogRefusal`, `CheatSheetEntry` and the open-dialog state |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The dialog trees themselves are declared in `../dialogs.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^pages_dialogs::/)) or (binary(=ui_a) and test(/^pages_dialogs_state::/))'`.

## Dependencies

### Internal
`super` (`dialogs.rs`), `crate::toolkit`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

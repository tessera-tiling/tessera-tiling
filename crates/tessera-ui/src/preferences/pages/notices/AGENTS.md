# crates/tessera-ui/src/preferences/pages/notices

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
State of the window notices: the toast that says a change was saved or not, and the failure band that keeps what the session refused, with the retry.

## Key Files
| File | Description |
|---|---|
| `state.rs` | `NoticesRequest`, `NoticesState` |
| `voice.rs` | What the notices tell the reader without drawing it |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The toast and banner trees are in `../notices.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^pages_notices::/)) or (binary(=ui_a) and test(/^pages_notices_state::/))'`.

## Dependencies

### Internal
`super` (`notices.rs`), `crate::toolkit`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

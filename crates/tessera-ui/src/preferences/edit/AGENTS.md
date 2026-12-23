# crates/tessera-ui/src/preferences/edit

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Turns an edit of one native control into the `PreferencesChange` the window dispatches for that row. It holds no toolkit type.

## Key Files
| File | Description |
|---|---|
| `../edit.rs` | `Edit` enum and constants (`ASSIGNMENTS`, `RULES_LIST`, `TITLES`) |
| `control_id.rs` | The table of native control ids (`RowBody`, `row_body`) |
| `bounds.rs` | `number_bounds`, `slider_bounds`, `slider_error_message` |
| `assignments_text.rs` | Text codec of the assignment and title tables (`titles_text`, `assignments_text`) |
| `tests.rs`, `tests_more.rs` | Unit tests, `mod`-declared from `../edit.rs` |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- A new numeric control needs its range in `bounds.rs` and a `ControlId` entry.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --lib preferences::edit`; `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^control_plan::/)) or (binary(=ui_c) and test(/^config_key_bounds::/))'`.

## Dependencies

### Internal
`crate::preferences` (`PreferencesChange`), `tessera-settings`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

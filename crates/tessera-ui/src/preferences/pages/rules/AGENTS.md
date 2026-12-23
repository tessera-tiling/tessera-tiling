# crates/tessera-ui/src/preferences/pages/rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
State of the Rules page and its editor: the rules the session holds, the window the tester shows, which dialog is open with the form it edits, and the undo notice.

## Key Files
| File | Description |
|---|---|
| `state.rs` | `RulesPageState` (`RulesSnapshot`, `RulesRequest` and `RuleEditor` are in `crate::view_model`) |
| `state/` | `RulesPageState` handlers: `pick.rs`, `events.rs`, `editing.rs`, `moves.rs` |
| `ids.rs`, `rows.rs`, `listing.rs`, `tester.rs`, `sections.rs` | Parts of the Rules page tree (`../rules.rs`): ids, rule rows, the list, the tester verdict, the small/other windows sections |

## Subdirectories
| Directory | Purpose |
|---|---|
| `state/` | Handlers of `RulesPageState` (see `state/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The page and dialog trees are in `../rules.rs` and `../rule_editor.rs`; rule types are in `crate::view_model::pages::rules`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_rules_state::/)) or (binary(=ui_d) and test(/^pages_rules::/)) or (binary(=ui_d) and test(/^rules_state::/)) or (binary(=ui_b) and test(/^rules_undo::/))'`.

## Dependencies

### Internal
`crate::view_model::pages::rules`, `crate::preferences::rule_form`, `tessera-settings`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-ui/src/preferences/rule_form

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
What a rule editor decides for every provider: the form that describes a rule (which window, how it matches, what it does) and the change that saves it.

## Key Files
| File | Description |
|---|---|
| `../rule_form.rs` | `RuleMatch`, `RuleTarget`, the form and `workspace_effect_unavailable` |
| `tests.rs` | Unit tests |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --lib preferences::rule_form`; `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^rules_edit::/))'`.

## Dependencies

### Internal
`crate::view_model::pages::rules`, `tessera-core::rules`, `tessera-settings`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

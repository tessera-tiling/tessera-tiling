# crates/tessera-ui/src/view_model/pages/rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Window rules: condition and effect types, the Rules page rows and state machine, the editor plan, the tester verdict and the window picker.

## Key Files
| File | Description |
|---|---|
| `../rules.rs` | Module doc, re-exports, `RulesRequest`, `RulesSnapshot`, `RuleEditor` |
| `condition.rs` | `RuleCondition`, `RuleEffect`, `RuleSource` |
| `row.rs` | Rules page rows, `ReplacePlan`, `RuleBehavior` |
| `state.rs`, `state/` | `RulesState`; its asks (`asks.rs`) and how a pending change settles (`settle.rs`) |
| `editor.rs` | `RuleEditorPlan`, `RuleReach`, `RulePreview` |
| `tester.rs` | `RuleVerdict`, `VerdictLine`, `FloatCause` |
| `picker.rs` | `OpenWindowRow`, `WindowPlacement`, `OpenWindows` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `state/` | Asks and settling of `RulesState` (see `state/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The page tree is in `src/preferences/pages/rules.rs` and its state in `src/preferences/pages/rules/state.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^rules_state::/)) or (binary(=ui_d) and test(/^rules_edit::/)) or (binary(=ui_b) and test(/^rules_undo::/)) or (binary(=ui_c) and test(/^rule_verdict::/)) or (binary(=ui_d) and test(/^rule_tester::/))'`.

## Dependencies

### Internal
`tessera-core::rules`, `tessera-settings`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

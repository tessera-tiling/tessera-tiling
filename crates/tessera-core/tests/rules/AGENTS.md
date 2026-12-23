# crates/tessera-core/tests/rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Window rules: identity matching, float and unmanaged verdicts, workspace assignment, precedence and tie-breaks.

## Key Files
| File | Description |
|---|---|
| `identity_contract.rs`, `application_identity_rules_contract.rs`, `cross_platform_identity_matching.rs`, `identity_selector_and_window_rules_invariants.rs` | Identity matching and selectors. |
| `class_pattern.rs`, `title_pattern.rs`, `title_rules.rs` | Patterns copied from a window class or title. |
| `window_rule_precedence_and_tiebreak_contract.rs`, `disabled_rules.rs`, `scoped_workspace_rules.rs` | Precedence, disabled rules, scoped workspace rules. |
| `window_evaluator.rs`, `inventory_eligibility.rs`, `window_inventory_truth_table.rs` | Placement verdict over known and unknown facts, inventory eligibility. |
| `floating_small_windows.rs`, `floating_rule_list.rs`, `maximized_window.rs`, `deferred_floating_reconciliation.rs`, `window_verdicts.rs` | Float verdicts and deferred floating. |
| `snapshot_rule_matching.rs` | Focus candidates, floating of windows on another space, and macOS application identity. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_behavior` (this directory is module `rules` of that target, declared in `tests/rules.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/rules.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

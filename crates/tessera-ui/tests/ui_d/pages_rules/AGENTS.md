# crates/tessera-ui/tests/pages_rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Rules page and the rule editor declared as trees: stable ids, spacing names, one dialog size no form state can shrink, catalog ids read by every node. The directory is one integration-test target named `pages_rules` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `editor_fields.rs`, `row_buttons_and_texts.rs`, `verdicts_and_defaults.rs`, `small_window_numbers.rs`, `row_summary.rs`, `support.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^pages_rules::/))'`.

## Dependencies

### Internal
`tessera-core::rules`, `tessera-settings`, `tessera-ui::preferences::pages::{rules, rule_editor}`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

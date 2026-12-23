# crates/tessera-ui/tests/pages_rules

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Rules page and the rule editor declared as trees: stable ids, spacing names, one dialog size no form state can shrink, catalog ids read by every node. The directory is one integration-test target named `pages_rules` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `editor_fields.rs` | Page and editor goldens, and the fields and spacing of the editor form |
| `row_buttons_and_texts.rs` | Rule row buttons, catalog texts, and the editor footer and window pick |
| `verdicts_and_defaults.rs` | Test verdict, default choices and the look of rule rows |
| `small_window_numbers.rs` | Small-window row: where the line breaks and the number stacks its title |
| `row_summary.rs` | The row summary is a readable sentence in every locale |
| `support.rs` | Fixtures and helpers shared by the parts |

## Subdirectories
| Directory | Purpose |
|---|---|
| `snapshots/` | `insta` snapshots of this target (data, no AGENTS.md) |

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

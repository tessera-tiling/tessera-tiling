# crates/tessera-ui/tests/pages_rules_state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
State of the Rules page and its editor: every neutral event the page and dialog take, the trees they answer with and what they ask the session for. The directory is one integration-test target named `pages_rules_state` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `tester_and_editor.rs`, `save_and_apply.rs`, `language_and_small_window.rs`, `drops.rs`, `pick_on_leave.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_rules_state::/))'`.

## Dependencies

### Internal
`tessera-settings`, `tessera-ui::preferences::pages::rules`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-ui/tests/pages_rules_state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
State of the Rules page and its editor: every neutral event the page and dialog take, the trees they answer with and what they ask the session for. The directory is one integration-test target named `pages_rules_state` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules |
| `tester_and_editor.rs` | The tester, opening and closing the editor, its fields, and where the focus goes |
| `save_and_apply.rs` | Saving, removing, undoing and moving rules, refusals of the session, and refreshes while the editor is open |
| `language_and_small_window.rs` | A language change with the editor open, the small-window limit, picks by click and hand-written rules |
| `drops.rs` | Dropping an area rule in a new place, and refused drops |
| `pick_on_leave.rs` | Leaving the page ends a running pick |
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

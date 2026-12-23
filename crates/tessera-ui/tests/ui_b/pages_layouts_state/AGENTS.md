# crates/tessera-ui/tests/pages_layouts_state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
State of the Layouts page: every neutral event it takes, the tree it answers with and what it asks the session for. The directory is one integration-test target named `pages_layouts_state` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `card_actions.rs` | Show, use, move, drop and remove a layout card, with refusals |
| `capacity_and_samples.rs` | Number fields, sample window count, folder button and refused settings |
| `unsaved_values.rs` | A control keeps the value that the session could not write |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_layouts_state::/))'`.

## Dependencies

### Internal
`tessera-ui::preferences::pages::layouts_state`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

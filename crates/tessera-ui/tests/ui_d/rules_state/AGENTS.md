# crates/tessera-ui/tests/rules_state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Rules page: the list of rules and the edits it takes, the verdict for a window, the areas it groups and the windows it offers to pick. The directory is one integration-test target named `rules_state` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `edit.rs` | Rule list and edits |
| `verdict.rs` | Verdict, cause, default note |
| `areas.rs` | Area groups, empty texts, workspace switch |
| `picker.rs` | Preview of reached windows and application names |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^rules_state::/))'`.

## Dependencies

### Internal
`tessera_ui::preferences` (rules types, defined in `view_model::pages::rules`), shared `../common/` (`rules`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

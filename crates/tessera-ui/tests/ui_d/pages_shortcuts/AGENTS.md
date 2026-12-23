# crates/tessera-ui/tests/pages_shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Shortcuts page declared once: filter chips, search entry, one row per command with a recorder leaf, conflict banner and the hint above the base combinations. The directory is one integration-test target named `pages_shortcuts` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `golden_and_default_state.rs`, `chips_and_compact_rows.rs`, `row_titles_and_anchors.rs`, `filter_segments.rs`, `compact_rows_and_collisions.rs`, `support.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^pages_shortcuts::/))'`.

## Dependencies

### Internal
`tessera-ui::preferences::{ModifierNames, combination_label, edit}`, shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

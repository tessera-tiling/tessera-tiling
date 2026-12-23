# crates/tessera-ui/tests/pages_layouts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Layouts page declared once: the cycle gallery, the add choice, cycle keys and the "Where to use" table. The directory is one integration-test target named `pages_layouts` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `golden_and_table.rs`, `table_and_folder.rs`, `accent_previews.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_layouts::/))'`.

## Dependencies

### Internal
`tessera-core::layout`, `tessera-ui::preferences::pages::layouts`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

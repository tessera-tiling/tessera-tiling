# crates/tessera-ui/tests/pages_rows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The generic rows of a Preferences page: a group per run of controls, a row per control with the node its kind asks for, ids by control id, spacing by name. The directory is one integration-test target named `pages_rows` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `page_goldens.rs`, `number_rows.rs`, `slider_wrapping.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^pages_rows::/))'`.

## Dependencies

### Internal
`tessera-ui::preferences::pages::rows`, shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

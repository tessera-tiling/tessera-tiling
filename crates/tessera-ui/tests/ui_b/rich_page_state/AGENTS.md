# crates/tessera-ui/tests/rich_page_state

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Toolkit-independent state of the rich preference pages (layout gallery, rules editor, diagnostics), so it runs on every CI leg. The directory is one integration-test target named `rich_page_state` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `layout_table.rs`, `layout_texts.rs`, `layout_gallery.rs`, `diagnostics_and_rules_state.rs`, `add_rule.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |
| `layout_table.rs`, `layout_texts.rs` | Layout table and texts of the gallery |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^rich_page_state::/))'`.

## Dependencies

### Internal
`tessera-core`, `tessera-settings`, `tessera_ui::view_model` (rich page state, re-exported by `tessera_ui::preferences`), shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

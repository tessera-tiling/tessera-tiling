# crates/tessera-ui/tests/pages_settings

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The settings pages (Application, Appearance, Mouse), the permission consent and the integration group, pinned by id, order, kind and `LayoutSpec` with the frames they solve to, then every state transition their state object owns. The directory is one integration-test target named `pages_settings` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `page_goldens.rs`, `mouse_link_and_sections.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^pages_settings::/))'`.

## Dependencies

### Internal
`tessera-settings`, `tessera-ui::integration`, shared `../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

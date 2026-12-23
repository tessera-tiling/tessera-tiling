# crates/tessera-ui/tests/toolkit_layout

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The layout resolver: structure declared in the tree plus a table of native values gives frames that never overlap, stay inside the viewport and mirror exactly in right-to-left. The directory is one integration-test target named `toolkit_layout` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `goldens_and_tokens.rs`, `compact_hints.rs`, `row_wrapping.rs`, `support.rs` | Domain-named test modules, `mod`-declared from `main.rs` |
| `support.rs` | Fixtures and helpers shared by the parts |
| `golden/` | Golden dumps of the reference tree (`light.txt`, `compact.txt`, `rtl.txt`, `text_150.txt`), `include_str!`-ed by `support.rs` (data) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^toolkit_layout::/))'`.

## Dependencies

### Internal
`tessera-ui::toolkit::{layout, component, drawn, id}`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

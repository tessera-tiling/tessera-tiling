# crates/tessera-ui/tests/preview

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The neutral preview model: the palette the toolkits paint with, the scene they draw and the pose of every window in it. The directory is one integration-test target named `preview` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `palette.rs` | Main and other window colours in both themes; the "+N" rule of a thumbnail |
| `widget_model.rs` | Window arrival, settle and the timeline |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^preview::/))'`.

## Dependencies

### Internal
`tessera-core::layout`, `tessera-ui::preview`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

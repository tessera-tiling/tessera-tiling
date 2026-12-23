# crates/tessera-ui/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Holds the single example binary of the crate.

## Key Files
| File | Description |
|---|---|
| `generate_layout_svgs.rs` | Writes one animated preview SVG per supported layout into `crates/tessera-ui/assets/layouts/`, using `build_scene` and `render_svg` with `DrawnValues` |

## For AI Agents

### Working In This Directory
The example only calls public `tessera_ui` items (`preview::build_scene`, `preview::svg::render_svg`, `preferences::layout_preview_slug`, `toolkit::drawn::DrawnValues`); keep it that way. It writes under `assets/layouts/`.

### Testing Requirements
`cargo run -p tessera-ui --example generate_layout_svgs`; the output is checked by `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^layout_svgs::/))'`.

## Dependencies

### Internal
`tessera-core` (`geometry::Insets`, `layout::{LayoutId, LayoutOptions}`) and `tessera-ui` public API.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

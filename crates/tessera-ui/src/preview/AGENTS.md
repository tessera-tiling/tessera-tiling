# crates/tessera-ui/src/preview

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Pure, toolkit-free layout preview: the scene of a layout built from the core layout engine, easing and poses, palette, and the ready-to-draw picture and thumbnail plans a library paints.

## Key Files
| File | Description |
|---|---|
| `../preview.rs` | `PreviewColorScheme`, `SAMPLE_WINDOWS`, `stands_still` |
| `build.rs` | `build_scene`, `build_scene_with`, `arrangement_frames` |
| `scene.rs` | `PreviewScene`, `PreviewWindow`, `WindowPose` |
| `easing.rs` | `EASING`, `ease`, `SWAP_MS`, pose along the timeline |
| `palette.rs` | `PreviewColor`, `PreviewPalette`, `WindowColors` |
| `plan.rs`, `picture.rs` | What a library draws for a picture (`PictureFit`, `RoundRect`, `PaletteRole`); `scene_plan`, `scene_plan_settled` |
| `cells.rs` | Cells of the thumbnail on an area card |
| `spacing.rs`, `spacing_svg.rs`, `screen.rs` | Spacing preview values, SVG still, screen frame |
| `svg.rs` | `render_svg`, `render_svg_with` |
| `tiles.rs` | `hud_tiles`, `hud_tiles_for`, `HUD_SAMPLE_WINDOWS` |
| `tiles/card.rs` | `HudThumbnailPlan`, `HudTilePlan`, `HudBadgePlan`: backdrop, tiles and the "+N" badge |
| `tiles/menu.rs` | `MenuThumbnailPlan`, `MenuTilePlan`, `MenuBadgePlan` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `tiles/` | Thumbnail plans of a layout for two surfaces: the notice/area card and the tray menu entry |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Colours come from `DrawnValues`/`PaletteRole`, never literals chosen by a library.
- `svg.rs` output is committed under `../../assets/layouts/`; regenerate with the example after a visible change.
- `tiles/`: Plans are values; a library only paints them. Tests: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^preview_thumbnail::/)) or (binary(=ui_c) and test(/^menu_thumbnail_size::/)) or (binary(=ui_c) and test(/^hud_card::/))'`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^preview::/)) or (binary(=ui_c) and test(/^preview_scene::/)) or (binary(=ui_c) and test(/^preview_palette::/)) or (binary(=ui_d) and test(/^preview_animates::/)) or (binary(=ui_b) and test(/^preview_thumbnail::/)) or (binary(=ui_d) and test(/^preview_decorative::/)) or (binary(=ui_a) and test(/^spacing_preview::/)) or (binary(=ui_c) and test(/^layout_svgs::/))'`.

## Dependencies

### Internal
`tessera-core` (`layout`, `geometry`), `crate::toolkit::drawn`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

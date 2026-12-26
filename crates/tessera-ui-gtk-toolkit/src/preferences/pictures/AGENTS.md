# crates/tessera-ui-gtk-toolkit/src/preferences/pictures

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The pictures of the Preferences window, painted from what `tessera-ui` declares: the screen with its windows, layout thumbnails, the spacing picture and the Mouse option diagram. These are content the application draws.

## Key Files
| File | Description |
|---|---|
| `picture.rs` | The peer part of a drawing area: holds the declaration, the picture clock and area size. Respects desktop motion settings (a timer ticks only when animations run). |
| `../pictures.rs` | Module root; `draw_diagram`: the picture beside a Mouse option, via `CairoVectorPainter` and `paint_mouse_diagram`. |
| `layout_preview.rs` | Painters turning a `PicturePlan` into Cairo strokes (`draw_plan`, `palette_for_scheme`, `ThumbnailPaint`, `PreviewPaint`). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `layout_preview/` | Unit tests for `layout_preview.rs`, measured on a rendered Cairo surface |

## For AI Agents

### Working In This Directory
- Geometry and palettes come from `tessera-ui` (`PicturePlan`, `DiagramGeometry`, `PreviewPalette`); do not add literal colours or sizes.
- With motion off, draw the settled arrangement statically and start no timer.
- `layout_preview/`: Assert on rendered pixels or painter output, never on source text.

### Testing Requirements
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib layout_preview`
- Geometry via the window: `--test preferences_areas`.

## Dependencies

### Internal
- `tessera-ui` (`toolkit::paint`, `VectorPainter`), `crate::hud::paint::CairoVectorPainter`.

### External
- `gtk4` (Cairo).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-ui-gtk-toolkit/src/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The parts of the HUD driven from `../hud.rs`: its window, its stylesheet and its painter.

## Key Files
| File | Description |
|---|---|
| `badge.rs` | The badge of Tessera over a card and over the shortcuts panel: image, shadow and the place the core gives. |
| `paint.rs` | `CairoVectorPainter`: the Cairo implementation of `VectorPainter` for GTK 4 drawing areas and HUD cards; `paint_thumbnail`, the layout thumbnail of a card. |
| `style.rs` | The HUD stylesheet and colours from the core's drawn values; `DisplayStyle` of the card. |
| `window.rs` | `HudWindow`: the GTK window of the HUD card, its placement, fitting and teardown. |
| `tests.rs` | Unit tests of the HUD. |
| `first_paint.rs` | X11 background picture before the first map, for a session without a compositor |

## For AI Agents

### Working In This Directory
- The painter only strokes what the neutral `tessera_ui::toolkit::paint` functions describe; put no design value here.

### Testing Requirements
- HUD window tests: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test hud --test-threads 1`.

## Dependencies

### Internal
- `tessera-ui` (`VectorPainter`, `toolkit::paint`).

### External
- `gtk4` (Cairo through `gtk4::cairo`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

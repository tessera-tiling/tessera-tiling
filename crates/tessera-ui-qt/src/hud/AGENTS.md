# crates/tessera-ui-qt/src/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The parts of the Qt HUD: the card QML draws and the window it lives in.

## Key Files
| File | Description |
|---|---|
| `card.rs` | Frames, colours, style and motion JSON; the card content and the rectangle Qt measures |
| `layer.rs` | `QtHudLayer`: the X11 Tool window or the Wayland layer-shell overlay, the QML it loads and the screens |
| `tests.rs` | Unit tests of the HUD and of `QtVectorPainter` |

## For AI Agents

### Working In This Directory
Paints what the `tessera-ui` HUD model says; the card measures come from the core (`style_controller.rs` in the bridge), not from literals here. The HUD itself is `../hud.rs`.

### Testing Requirements
HUD tests: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (`tests/qt_ui/hud.rs`), and `env QT_QPA_PLATFORM=xcb cargo test -p tessera-ui-qt --test x11` in the `x11` live session.

## Dependencies

### Internal
`tessera_ui::hud`, `../hud.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

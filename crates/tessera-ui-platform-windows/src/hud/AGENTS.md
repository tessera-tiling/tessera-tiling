# crates/tessera-ui-platform-windows/src/hud

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The HUD overlay: pure staging of the card on the root-chosen monitor, and the WinUI overlay window that shows it. The parent `../hud.rs` holds `Win32HudSurface`.

## Key Files
| File | Description |
|---|---|
| `badge.rs` | The mark of Tessera and its shadow at the core's rectangle, for the card and the shortcuts panel. |
| `badge_window.rs` | The windows of the badge, one for the card, which draws its shadow too, and one for the shortcuts panel: they take no click and no focus, and a screen reader does not find them. |
| `colors.rs` | The colours of the card: of the roles the core names, or of the contrast theme in use. |
| `overlay.rs` | The native window of the card: how it is found, its opacity and which clicks it takes. |
| `stage.rs` | HUD card without Win32: the monitor holds the work area the root hands over (`HudSurface::place_within`), the monitor scale and the core `fit_card` result; lengths in device pixels unless logical. |
| `window.rs` | The HUD card window on the WinUI shell: borderless overlay shown without activation, click-through unless the card has buttons, and closed when its time is up; it draws the core metrics. Known deviation: it estimates the text size with its own factors (0.56 of the font size per character, 1.4 per line) and gives each button its own width margin and height (40). |

## For AI Agents

### Working In This Directory
- The HUD picks no screen of its own: placement and size come from the core (`place_within`, `fit_card`). Convert between logical and device pixels with the `util` helpers (`scale_dpi` to device, `to_logical` back), not ad hoc math.
- `overlay.rs` and `window.rs` are Windows-only FFI: `SAFETY` comments and no leaked GDI objects.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-windows`. The live HUD tests are in `crates/tessera-ui-windows/tests/` (`surface_hud_stacking`, `hud_card_core`) and need a Windows desktop.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

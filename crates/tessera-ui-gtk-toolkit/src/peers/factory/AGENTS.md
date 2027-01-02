# crates/tessera-ui-gtk-toolkit/src/peers/factory

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The parts of `GtkFactory` (module root `../factory.rs`): they realize each node kind as a native GTK peer.

## Key Files
| File | Description |
|---|---|
| `adopt.rs` | Adopts, mounts, replaces and rehomes widgets in their parents, and records each placement. |
| `board.rs` | Grids, boards, cards and rows, with drag, drop and press handlers. |
| `build.rs` | Builds chips, buttons, text lines, banners, windows, sheets, toasts and sizes. |
| `containers.rs` | Realizes window, header, footer, sidebar, navigation, search, pages, groups and lists. |
| `content.rs` | Realizes diagrams, previews, notes, feedback and info lines, banners and tables. |
| `control.rs` | What every control gets: properties, relations, notes, tooltips, presses and the event reporter. |
| `control/mark.rs` | The drag grip, the application icon of a row and the default button of a window. |
| `controls.rs` | Realizes switches, choices, radios, entries, colours, buttons, links, text fields and chips. |
| `glyph.rs` | Themed and drawn icons, button glyphs, targets and banner glyphs. |
| `layout.rs` | Shared layout helpers for windows, lines, titles and value columns. |
| `number.rs` | The spin button of a number, its slider and unit. |
| `style.rs` | The CSS classes of the peers and their rules, loaded from the drawn values of the core. |
| `surfaces.rs` | Realizes dialogs, sheets, toasts, the HUD, the tray menu, the recorder and the search popup. |
| `tests.rs` | Unit tests of the style rules, list rows and sidebar widths. |
| `view.rs` | Visible area, owner surface, compact layout, miniatures and boards of a realized tree. |

## For AI Agents
- Sizes and colours come from the node hints and the drawn values of the core; add no design literal.
- The display tests are `#[ignore]`d. Run the unit tests under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib --run-ignored all`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

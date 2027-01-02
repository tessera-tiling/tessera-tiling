# crates/tessera-ui-gtk-toolkit/src/preferences/chrome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The window frame of Preferences and the seams a look plugs into (module root `../chrome.rs`).

## Key Files
| File | Description |
|---|---|
| `look.rs` | `PlainLook`, the Xfce look used under xfwm4, and the plain page with its column. |
| `seams.rs` | `GtkLook`, `PageFrame`, `DialogHost`, `present_window` and the other seams of a look. |
| `sizing.rs` | Applies the window values of the core: sidebar width, held width and height, forbidden states and the section list. |
| `tiling.rs` | The tiling state the chrome shows, its header end and how it follows the tiling nodes of the core. |
| `tests.rs` | Unit tests of the Xfce title bar, held sizes and the plain look. |

## For AI Agents
- `tessera-ui-adwaita` implements `GtkLook`; check it when you change a seam.
- The display tests are `#[ignore]`d. Run the unit tests under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib --run-ignored all`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

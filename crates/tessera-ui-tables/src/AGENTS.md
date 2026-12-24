# crates/tessera-ui-tables/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The design value tables of every supported system, one module per system: the native value of each semantic name `tessera-ui` declares, as pure data.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list: `adwaita`, `gtk`, `iced`, `macos`, `qt`, `windows` |
| `gtk.rs` | `GnomeHig`, `XfceGreybird`, chrome and drawn-content CSS classes, `DARK_CLASS` |
| `gtk/chrome.rs`, `gtk/xfce.rs` | The `chrome` values of the plain GTK look and the `xfce` values of the Greybird design |
| `gtk/css.rs` | The CSS rules of the drawn-content classes of `GnomeHig` (cards, shortcut controls, status strip, chips, toast, overlay colours) |
| `adwaita.rs` | `Libadwaita` (stylesheet, colours, toast CSS); falls back to the GNOME HIG where libadwaita does not differ |
| `macos.rs` | `AppKitTable`, `SYSTEM_FONT_SIZE`, `font_size`, `font_weight_scale` |
| `windows.rs` | `Win32Translation` and the virtual-key constants |
| `iced.rs` | `IcedTable`: neutral-geometry translation for the opt-in iced provider |
| `qt.rs` | `QtTable`: Kirigami lengths in logical pixels, with the font measurements of the current window |

## Subdirectories
| Directory | Purpose |
|---|---|
| `gtk/` | Parts of `gtk.rs` (see `gtk/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Depend only on `tessera-ui`; no toolkit, OS API, live system reads or `unsafe`. A value the system reports at run time is a constant here, checked in the toolkit crate's host test. Tables supply values (known deviation: `QtTable::outline_floor` decides a contrast condition); structure, order and alignment come from the `tessera-ui` node.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-tables` (runs on every host; the unit tests are in the module of each table).

## Dependencies

### Internal
`tessera-ui` (`Spacing`, `ControlSize`, `Text`, `Measure`, `Color`, `DrawnValues`, `toolkit::layout::solve`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

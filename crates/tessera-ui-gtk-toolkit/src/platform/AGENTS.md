# crates/tessera-ui-gtk-toolkit/src/platform

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the GTK mechanism in `../platform.rs`.

## Key Files
| File | Description |
|---|---|
| `announce.rs` | `GtkScreenReaderAnnouncer`: AT-SPI announcements that survive a session with no AT bus. |
| `appearance.rs` | `GtkSystemAppearance`: the theme accent and the GTK settings that change it, behind the system appearance port of the core. |
| `x11.rs` | `x11_work_area`: the `_NET_WORKAREA` of the monitor that holds a rectangle. |

## For AI Agents
- Keep only mechanism here; the core decides what a change repaints.
- Run the tests under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

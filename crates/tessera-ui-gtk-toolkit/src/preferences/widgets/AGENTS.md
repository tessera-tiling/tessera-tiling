# crates/tessera-ui-gtk-toolkit/src/preferences/widgets

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The shared vocabulary of native controls that peers and looks build with. Rows, groups and pages are not built here; the core declares them as trees and `GtkFactory` realizes them. A look outside this crate (libadwaita) reuses the focus hand-off and announcement helpers.

## Key Files
| File | Description |
|---|---|
| `../widgets.rs` | Module root: `hand_focus_on`, `announce_on_window`, `choice_dropdown` (drop-down whose chosen text wraps), `name_control`, `colour_button`. |
| `common.rs` | Small labels and helpers: `children`, `find_where`, `weight`, `bold`, `heading`, `heading_with_level`, `repaint_whole_line`, focus and accessibility helpers. |

## For AI Agents

### Working In This Directory
- Add a helper only when two or more peers or looks share it; one-off widgets stay in the peer.
- Announcements go through `announce_on_window`, which uses `crate::platform` so a session without an AT bus does not crash.

### Testing Requirements
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test peer_factory --test a11y --test-threads 1`.

## Dependencies

### Internal
- `crate::announce`, `tessera-ui` heading levels.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

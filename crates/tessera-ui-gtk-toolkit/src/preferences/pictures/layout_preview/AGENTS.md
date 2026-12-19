# crates/tessera-ui-gtk-toolkit/src/preferences/pictures/layout_preview

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Unit tests for `../layout_preview.rs`, measured on a rendered Cairo surface.

## Key Files
| File | Description |
|---|---|
| `tests.rs` | Colours of the main window and the others in both themes, border and corner of a window, the line under the title bar, and the "+N" badge of a maximized thumbnail. |

## For AI Agents

### Working In This Directory
- Assert on rendered pixels or painter output, never on source text.

### Testing Requirements
- `cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib layout_preview` (Linux; use `xvfb-run -a dbus-run-session --` if GTK needs a display).

## Dependencies

### Internal
- `../layout_preview.rs`, `tessera-ui` preview palettes.

### External
- `gtk4` (Cairo).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

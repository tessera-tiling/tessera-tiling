# crates/tessera-ui-gtk-toolkit/src/preferences/window/page

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of `PageView` (module root `../page.rs`).

## Key Files
| File | Description |
|---|---|
| `editor.rs` | Follows the rule editor, opens it and shows its sheets. |
| `keys.rs` | Installs the shortcuts of a page, runs each key and draws the order hint. |
| `names.rs` | Sets the accessible names of the parts of the Areas, Shortcuts, Rules, editor and About pages. |
| `text_style.rs` | Measures the page again when the desktop changes its font, text scale or theme. |

## For AI Agents
- Run the tests under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

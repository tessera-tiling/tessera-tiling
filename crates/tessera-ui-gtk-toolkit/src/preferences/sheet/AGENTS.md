# crates/tessera-ui-gtk-toolkit/src/preferences/sheet

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Dialog hosts and the modal sheet of Preferences (module root `../sheet.rs`).

## Key Files
| File | Description |
|---|---|
| `dialogs.rs` | Dialog hosts of the plain and Xfce looks, and `UnsupportedDialog` for a dialog no look can show. |
| `plain_dialog.rs` | `PlainDialog`: a sheet in its own window or in a layer of its owner window, with footer, close button, default widget and focus. |
| `tests.rs` | Unit tests of sheet behaviour; they need a display. |

## For AI Agents
- The display tests are `#[ignore]`d. Run the unit tests under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib --run-ignored all`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

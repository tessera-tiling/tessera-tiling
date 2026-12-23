# crates/tessera-ui-gtk-toolkit/src/peers/recorder

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the shortcut recorder peer (`../recorder.rs`).

## Key Files
| File | Description |
|---|---|
| `keys.rs` | Translates GTK key events, modifiers and key codes into the neutral shortcut grammar. |
| `tests.rs` | Unit tests of the recorder: inhibit requests, focus loss, Escape and prompt text. |

## For AI Agents
- The display tests are `#[ignore]`d. Run the unit tests under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib --run-ignored all`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

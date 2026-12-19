# crates/tessera-ui-qt/tests/x11

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The `x11` binary: Qt tests that need an X server (the HUD card as an X window, stacking, a chord held by another client), on the xcb platform inside the private server of the `x11` live session.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Binary entry and module list; documents what it does not prove |
| `hud.rs, hud_position.rs` | HUD card size and position |
| `preferences_stacking.rs, window.rs, capped_window.rs` | Preferences window stacking, size and cap |
| `shortcut.rs` | Chord another client holds on the root window |
| `accent_click.rs` | Colour row click (loads `../qml/ColorRowClick.qml`) |

## For AI Agents

### Working In This Directory
Never run against a user's display or session bus. A module whose prerequisite is missing prints `UNRUN <prerequisite>`.

### Testing Requirements
`env QT_QPA_PLATFORM=xcb cargo test -p tessera-ui-qt --test x11` in the `x11` live session (`test = false`, so a plain `cargo nextest run --locked -p tessera-ui-qt` skips it).

## Dependencies

### Internal
`../support/` (`x11.rs`), `tessera-ui-qt` HUD and window.

### External
`x11rb`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

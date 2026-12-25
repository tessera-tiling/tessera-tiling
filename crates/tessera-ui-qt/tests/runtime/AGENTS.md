# crates/tessera-ui-qt/tests/runtime

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The `runtime` binary: Qt tests that start Qt through `QtRuntime`, the object the composition root holds, sharing its one Qt application.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Binary entry and module list |
| `accent.rs` | Accent colour through the runtime |
| `count.rs` | The number of main windows under the pointer of KWin and real keys moves two windows (KDE Plasma; runs alone, and only in a `kwin-wayland` live session) |
| `hud_click.rs` | The pointer of KWin on the HUD card, its button, its badge and the clear room around it (KDE Plasma; runs alone, and only in a `kwin-wayland` live session) |
| `language.rs` | Language switch |
| `reload.rs` | Preferences reload |
| `tray_open_page.rs` | Tray "open this page" |
| `undo.rs` | Undo of a setting over the real session of KDE Plasma; runs alone, and only in the `kwin-wayland` live session |

## For AI Agents

### Working In This Directory
Tests here own the whole runtime; tests that build their own window state belong in `../qt_ui`. Opt-in binary, exits 3 when a prerequisite is missing.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test runtime`.

## Dependencies

### Internal
`../support/` (`runtime.rs`, `wait.rs`), `tessera-ui-qt` `QtRuntime`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

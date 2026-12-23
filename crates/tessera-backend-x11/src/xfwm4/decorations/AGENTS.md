# crates/tessera-backend-x11/src/xfwm4/decorations

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the decoration code declared in `../decorations.rs`, which hides and restores xfwm4 decorations through `_MOTIF_WM_HINTS`.

## Key Files
| File | Description |
|---|---|
| `property.rs` | Reads and writes of the `_MOTIF_WM_HINTS` value that Tessera saves and restores. |
| `restore.rs` | Restores hidden decorations: one batch of writes, then the settle of each frame. |

## For AI Agents

### Working In This Directory
Keep the original hints on the window before you hide a frame.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib --test x11_behavior`; the live decoration tests run with `cargo nextest run --locked -p tessera-backend-x11 --test smoke_x11 --run-ignored only` inside the `x11` live session.

## Manual Notes

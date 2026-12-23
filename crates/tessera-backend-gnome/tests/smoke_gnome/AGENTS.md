# crates/tessera-backend-gnome/tests/smoke_gnome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Live tests against the shipped `extension.js` in a real headless GNOME Shell. Outside the `gnome-wayland` live session they report UNRUN.

## Key Files
| File | Description |
|---|---|
| `wayland_live.rs` | Contract of the shipped extension: geometry, observer, modal and transient windows, socket permissions |
| `wayland_drag_live.rs` | A pointer drag is reported as drag began and drag ended |
| `wayland_hotkeys_live.rs` | A grabbed accelerator reaches the app; a Shell binding is reported as a collision |
| `wayland_window_workspace_live.rs` | A window moves to another workspace and back, confirmed by the Shell |
| `wayland_workspaces_live.rs` | Workspace count, switching and the inspection list of the session |

## For AI Agents

### Working In This Directory
These are modules of `../smoke_gnome.rs`. The tests share one Shell, so they run one at a time. Tests that replace the Shell are separate binaries.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --test smoke_gnome --run-ignored only` in the `gnome-wayland` live session.

## Dependencies

### Internal
`tessera-backend-gnome` (`doubles::gnome_live`), `tessera-backend`, `tessera-backend-bridge`, `tessera-core`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

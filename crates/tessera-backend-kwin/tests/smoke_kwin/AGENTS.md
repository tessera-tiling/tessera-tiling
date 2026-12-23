# crates/tessera-backend-kwin/tests/smoke_kwin

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Modules of the live `smoke_kwin` target, run against a headless `kwin_wayland --virtual`.

## Key Files
| File | Description |
|---|---|
| `kwin_live.rs` | Helpers for live tests, shared with `../smoke_kwin_restart.rs`. |
| `wayland_live.rs` | Geometry, event and idle-session contracts against the shipped script. |
| `wayland_daemon_restart.rs` | A restarted daemon reconnects and adopts the open windows again. |
| `window_pick_live.rs` | A real click in KWin's selector picks the window under it. |
| `workspace_enumeration_live.rs` | The script reports the desktop count that KWin reports. |

## For AI Agents

### Working In This Directory
`../smoke_kwin.rs` declares these modules. Run them only inside the `kwin-wayland` live session, never on the user's desktop.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-kwin --test smoke_kwin --run-ignored only` inside the `kwin-wayland` live session.

## Manual Notes

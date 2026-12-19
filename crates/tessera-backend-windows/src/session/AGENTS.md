# crates/tessera-backend-windows/src/session

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
`WindowsUser32Session`, the `SessionDriver` of the Windows adapter, over the `Win32Client` seam.

## Key Files
| File | Description |
|---|---|
| `../session.rs` | Session driver; `map_call_error` maps `Win32CallError` to `BackendError` or `Denied` |
| `snapshot.rs`, `desktops.rs` | Window inventory; virtual-desktop GUIDs |
| `geometry.rs` | Monitor lookup, DPI and DWM frame-bound conversion |
| `events.rs`, `wake.rs` | System events mapped to backend events and pick lifecycle; auto-reset wake signal |
| `inspection.rs` | Read-only inspection of windows, applications and environment |
| `version_resource.rs` | Version resource reading (used by `system/` for application names) |
| `focus.rs` | Focus; confirmed by re-reading `GetForegroundWindow` |
| `placement.rs` | Window placement with `SetWindowPos` |
| `window_state.rs` | Minimize and related window state; size limits via `WM_GETMINMAXINFO` |
| `fullscreen.rs` | OS fullscreen on the window's monitor |
| `outputs.rs` | Monitor enumeration, work area, scale |
| `pointer.rs` | Pointer position (`GetCursorPos`) |
| `hotkeys.rs` | `RegisterHotKey` / `UnregisterHotKey` |
| `pick.rs` | Click pick: begin, cancel, deadline |

## For AI Agents

### Working In This Directory
- Compensate for invisible DWM borders (`DWMWA_EXTENDED_FRAME_BOUNDS`); re-place a window once when a cross-DPI move changes its margins.
- `WorkspaceEnumeration`, `WorkspaceActivation` and `WindowWorkspaceMove` are not served.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-windows --test contract --test windows_behavior`

## Dependencies

### Internal
`tessera-backend`, `tessera-core`, `../client.rs`, `../types.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

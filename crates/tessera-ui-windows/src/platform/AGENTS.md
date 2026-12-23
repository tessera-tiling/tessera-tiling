# crates/tessera-ui-windows/src/platform

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Windows-only FFI boundary of the provider (`#[cfg(windows)] pub mod platform`). `platform.rs` mounts `PreferencesWindow` inside the shared shell application of `tessera-ui-platform-windows`.

## Key Files
| File | Description |
|---|---|
| `../platform.rs` | WinUI 3 Preferences window entry: `open`, `reload`, `ask` and the `STYLE` constant (`"winui"`). |
| `theme.rs` | Colour scheme bridge: remembers the last published scheme for later windows and maps it to a window's requested theme. |
| `window.rs` | The native window frame: Win32 subclass, DPI, work area, minimum and track sizes. |
| `accent.rs` | Publishes the accent resolved on the system appearance thread to the WinUI windows |
| `folder.rs` | Owner-bound Win32 folder dialog: one local folder, cancel or failure |

## For AI Agents

### Working In This Directory
- This is the one module of Win32 FFI in the crate (`lib.rs` forbids `unsafe_code` off Windows). Tray, notifications, HUD, autostart, runtime, clipboard and similar services belong in `tessera-ui-platform-windows`, never here.
- Code here is `cfg(windows)`: verify with the cross scripts, not a host build.

### Testing Requirements
`cross clippy --target x86_64-pc-windows-msvc -p tessera-ui-windows`. Live-window tests (`tests/winui_*.rs`) need a Windows desktop session.

## Dependencies

### Internal
`tessera-ui`, `tessera-i18n`, `tessera-ui-tables`, `tessera-ui-platform-windows`.

### External
`windows`, `windows-reactor`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-backend-windows/src/system

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
`SystemWin32Client`, the real `Win32Client` over User32, DWM and `IVirtualDesktopManager`. Compiled only on Windows (`#[cfg(windows)]` in `lib.rs`); the only module tree that opts in to `unsafe` Win32 FFI.

## Key Files
| File | Description |
|---|---|
| `../system.rs` | `SystemWin32Client` |
| `conv.rs` | Win32 conversions and queries |
| `monitors.rs` | Monitor enumeration, records, per-monitor DPI awareness |
| `probe.rs` | System probe |
| `pick_hooks.rs` | Event production and click hooks |
| `pump_thread.rs` | Hook thread resources, setup and teardown |

## For AI Agents

### Working In This Directory
- Documented APIs only; no undocumented COM IIDs. Do not leak GDI or hook handles.
- WinEvent hooks and hotkeys run on the dedicated pump thread.

### Testing Requirements
Native tests run on Windows only: `cargo nextest run --locked -p tessera-backend-windows --test smoke_windows --run-ignored only --test-threads 1`. Lint from any host: `cargo clippy --target x86_64-pc-windows-msvc -p tessera-backend-windows -- -D warnings`.

## Dependencies

### Internal
`../client.rs`, `../pump.rs`, `../types.rs`.

### External
`windows`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

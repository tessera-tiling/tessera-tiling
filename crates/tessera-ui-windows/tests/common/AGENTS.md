# crates/tessera-ui-windows/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Fixtures the integration tests share, included by `mod common;` in the test targets under `tests/` (not a test target itself). Each test binary uses a subset, hence `#![allow(dead_code)]`.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Shared window rows, and the Windows-only helpers behind `#[cfg(windows)]`. |
| `uia.rs` | Windows-only UI Automation and message-pump helpers for live-window tests. |
| `work_area.rs` | The one place that reads, narrows and restores the desktop work area (`SPI_SETWORKAREA`), and gives the test process the DPI awareness of the application first. |

## For AI Agents

### Working In This Directory
- Keep Win32 helpers behind `#[cfg(windows)]` in `mod.rs`.
- Restore any system setting a helper changes (the work area) when the guard drops.

### Testing Requirements
No target of its own. It is exercised by `cargo nextest run --locked -p tessera-ui-windows --test missing_capabilities` (neutral) and the live `winui_*` targets (Windows desktop).

## Dependencies

### Internal
`tessera-core`, `tessera-settings`, `tessera-ui-platform-windows`.

### External
`windows`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

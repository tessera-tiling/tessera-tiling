# crates/tessera-backend-windows/tests/smoke_windows

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Native scenarios of the `smoke_windows` target (`../smoke_windows.rs`). They need an interactive Windows session.

## Key Files
| File | Description |
|---|---|
| `windows_native.rs` | Real-desktop scenarios: inventory and cloaking, shell restart, output ids, frames and physical sizes, a registered shortcut, the maximum window width, elevated windows, fullscreen and pick; a fixture window of the test process stands in for another application |
| `windows_pointer.rs` | The live pointer read is inside one of the outputs |

## For AI Agents
- Run one test at a time: the scenarios share the cursor and the client's window class.
- One scenario kills and restarts the shell, and one needs a registered scheduled task that opens an elevated window. Read the `#[ignore]` reason before you run a test.
- `cargo nextest run --locked -p tessera-backend-windows --test smoke_windows --run-ignored only --test-threads 1` on Windows.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

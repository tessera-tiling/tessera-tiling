# crates/tessera-backend-windows/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Contract tests over `FakeWin32Client` that run on any host, plus native scenarios that need an interactive Windows desktop.

## Key Files
| File | Description |
|---|---|
| `contract.rs` | Target root: `windows_session_contract.rs` (User32, UIPI, DWM and desktop GUID behaviour over the fake client) and `backend_conformance.rs` (shared backend contract binding) |
| `windows_behavior.rs` | Target root: `session_inspection.rs`, `eligibility.rs`, `events.rs`, `factory.rs`, `session_capabilities.rs`, `session_events.rs`, `session_pointer.rs`, `output_physical_size.rs` |
| `output_physical_size.rs` | Each output carries the physical size of its monitor in millimetres; a monitor without one is `NotProvided`, and a zero size is `Implausible` |
| `smoke_windows.rs` | Tier 4 target root: `smoke_windows/windows_native.rs`, `smoke_windows/windows_pointer.rs`; interactive Windows session only, `#[ignore]` |
| `smoke_windows_desktop.rs` | Tier 4 target: native desktop scenarios (tiling at each monitor scale, foreground rule, UIPI, `RegisterHotKey` across a reload, title reads, shell restart, display change) with a helper process of the same executable; interactive Windows session only, `#[ignore]` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `smoke_windows/` | Native scenarios of the `smoke_windows` target (`smoke_windows.rs`). They need an interactive Windows session |

## For AI Agents

### Working In This Directory
- Do not assert host registry build or edition strings. Native targets run only on Windows.
- `smoke_windows/`: Run one test at a time: the scenarios share the cursor and the client's window class. One scenario kills and restarts the shell, and one needs a registered scheduled task that opens an elevated window. Read the `#[ignore]` reason before you run a test. `cargo nextest run --locked -p tessera-backend-windows --test smoke_windows --run-ignored only --test-threads 1` on Windows.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-windows`; Tier 4: `cargo nextest run --locked -p tessera-backend-windows --test smoke_windows --run-ignored only --test-threads 1` and `--test smoke_windows_desktop -- --ignored --test-threads=1` on Windows.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-test-support`, `tessera-backend-windows`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

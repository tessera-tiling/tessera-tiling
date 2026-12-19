# crates/tessera-ui-platform-windows/src/runtime

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The hidden Win32 message-loop window behind the `Timers` port and wake triggers.

## Key Files
| File | Description |
|---|---|
| `native.rs` | Message-loop runtime: timers via `SetTimer`, `register_wake` via `PostMessageW`, callbacks run on the UI thread. |

## For AI Agents

### Working In This Directory
- Callbacks run on the UI thread only; a trigger before the loop starts or after it ends must neither panic nor run elsewhere.
- Off Windows the parent `../runtime.rs` exposes a no-op runtime.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-windows`. The wake behaviour is tested live by `cargo nextest run --locked -p tessera-ui-windows --test wake_registration` on Windows.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

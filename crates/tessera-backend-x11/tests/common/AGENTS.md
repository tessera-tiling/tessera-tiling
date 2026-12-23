# crates/tessera-backend-x11/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Plain helpers shared by the live X tests. A live test never waits a fixed time for xfwm4: it waits for the state it needs up to a deadline and reports what it waited for and what it last saw.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Wait-until helpers, X11 client-message and keymap helpers, display guard tests |
| `live_window.rs` | Live window object-mother |
| `pick.rs` | Live pick helpers shared by the pick suites |
| `wm_restart.rs` | `WmRestart`: replaces xfwm4 and owns the replacement until the test ends |
| `test_env.rs` | Re-exports `tessera_backend_test_support::live_session` (live-session guard) |

## For AI Agents

### Working In This Directory
Included by each test binary with `mod common;`, so unused items are expected (`#![allow(dead_code, unused_imports)]` in `test_env.rs`). Do not read the process environment outside the live-session guard.

### Testing Requirements
Exercised by the top-level targets in `../AGENTS.md`; the guard's own tests run with `cargo nextest run --locked -p tessera-backend-x11 --test x11_behavior` or `--test smoke_x11`.

## Dependencies

### Internal
`tessera-backend`, `tessera-core`, `tessera-backend-test-support`.

### External
`x11rb`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

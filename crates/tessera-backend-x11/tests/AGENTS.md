# crates/tessera-backend-x11/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of the xfwm4 adapter. Some are pure (keymap, chords, codec, EWMH decoding, fake-server contracts); the `*_live.rs`, `live_*.rs` and `*_contract.rs` suites that need a real X server and xfwm4 run only inside the isolated display harness.

## Key Files
| File | Description |
|---|---|
| `x11_behavior.rs` | One `x11_behavior` target, no X server, with the modules in the rows below |
| `ewmh_dispatch.rs`, `ewmh_snapshot.rs`, `ewmh_struts.rs` | EWMH client messages and frame encoding, decoding of window properties, and strut ranges |
| `decorations_codec.rs`, `keyboard_chords.rs` | `_MOTIF_WM_HINTS` codec; chord parsing, modifier masks and collisions |
| `window_lifecycle.rs`, `manageable_windows.rs`, `inventory_reconciliation.rs` | Debounced map, unmap and destroy; manageable-window rules; inventory sources and snapshot reconciliation |
| `pointer_warp.rs`, `randr_behavior.rs` | Pointer warp target; output identity, order and cache, and the built-in output |
| `debug_inspection.rs`, `xfwm4_factory_contract.rs` | Window inspection and redaction; which sessions the factory serves |
| `src_units/` | Tier 2 target `src_units`: the session drain, settle, sticky, inspection and output-cache behaviour over the scripted X server of `tessera_backend_x11::scripted_x` (`scripted_x.rs` adds the hand-advanced clock and the ordinary window state), through `tessera_backend_x11::session_internals`. |
| `contract.rs` | The adapter's `contract` target: the conformance kit (`contract/backend_conformance.rs`, `XfceHarness`) over the production session on the `x11` live session |
| `smoke_x11.rs` | Tier 4 target: every suite of `smoke_x11/` (semantic and operation contracts per facet, `live_*`, `*_live`, RandR dummy harness, pointer, wake, read cache, operation trace, root reads, plus `debug_inspection_live.rs` and `xfwm4_factory_live.rs`) against a real X server and xfwm4 |
| `smoke_x11_pick.rs` | Tier 4: `live_pick` and `live_pick_keyboard`, in their own process because the pick needs the pointer and stacking order to itself |
| `smoke_x11_wm_restart.rs` | Tier 4: replaces the running `xfwm4`, so it stays its own binary and runs last |

## Subdirectories
| Directory | Purpose |
|---|---|
| `smoke_x11/` | Modules of the live `smoke_x11` target; `live_pick*.rs` belong to `smoke_x11_pick`. All need a real X server, and all but `reread_contract.rs` need xfwm4 |
| `contract/` | Modules of the `contract` target: the backend conformance kit over the `Xfwm4Session` |
| `common/` | Plain helpers shared by the live X tests. A live test never waits a fixed time for xfwm4: it waits for the state it needs up to a deadline and reports what it waited for and what it last saw |

## For AI Agents

### Working In This Directory
- Never run a live suite on the user's display; use the isolated harness (the `x11` live session; `x11-dummy` for the RandR dummy tests, run with `-- --ignored`).
- A live test waits for the state it needs up to a deadline and reports what it last saw; it never sleeps a fixed time for xfwm4.
- Test fixtures stay here; the scripted X server is in `src/scripted_x.rs` behind `test-doubles`, which `dependency_rules` keeps out of every shipped build.
- `common/`: Included by each test binary with `mod common;`, so unused items are expected (`#![allow(dead_code, unused_imports)]` in `test_env.rs`). Do not read the process environment outside the live-session guard.
- `contract/`: `contract.rs` declares these modules and also takes `src_units/scripted_x.rs`.
- `smoke_x11/`: Add a new module to `smoke_x11.rs`. Never run these on the user's display, and never wait a fixed time for xfwm4.
- `src_units/`: `scripted_x.rs` is also compiled into the `contract` target. No display is needed.

### Testing Requirements
- Pure: `cargo nextest run --locked -p tessera-backend-x11 --test x11_behavior`
- Live: `cargo nextest run --locked -p tessera-backend-x11 --test contract --test smoke_x11 --run-ignored only` inside the `x11` live session (a module filter such as `xfwm4_semantic_contract::` narrows it).
- RandR dummy: `cargo nextest run --locked -p tessera-backend-x11 --test smoke_x11 randr_dummy --run-ignored only` inside the `x11-dummy` live session.

### Common Patterns
Each test target declares `mod common;` once at its root and its modules `use crate::common;`; the live-session guard comes from `tessera-backend-test-support` through `common/test_env.rs`.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-test-support`, `tessera-backend-x11` (with `test-doubles`), `tessera-core`.

### External
`x11rb` (with `damage` and `res`), `rustix`, `gio` (`wake_fd_live.rs`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

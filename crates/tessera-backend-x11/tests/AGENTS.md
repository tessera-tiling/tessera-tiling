# crates/tessera-backend-x11/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Integration tests of the xfwm4 adapter. Some are pure (keymap, chords, codec, EWMH decoding, fake-server contracts); the `*_live.rs`, `live_*.rs` and `*_contract.rs` suites that need a real X server and xfwm4 run only inside the isolated display harness.

## Key Files
| File | Description |
|---|---|
| `x11_behavior.rs` | One `x11_behavior` target, no X server: `ewmh_dispatch`, `ewmh_snapshot`, `ewmh_struts`, `decorations_codec`, `keyboard_chords`, `window_lifecycle`, `inventory_reconciliation`, `manageable_windows`, `pointer_warp`, and the policy tests of `debug_inspection` and `xfwm4_factory_contract` |
| `src_units/` | Tier 2 target `src_units`: the session drain, settle, sticky, inspection and output-cache behaviour over the scripted X server of `tessera_backend_x11::scripted_x` (`scripted_x.rs` adds the hand-advanced clock and the ordinary window state), through `tessera_backend_x11::session_internals`. |
| `contract.rs` | The adapter's `contract` target: the conformance kit (`contract/backend_conformance.rs`, `XfceHarness`) over the production session on the `x11` live session |
| `smoke_x11.rs` | Tier 4 target: every suite of `smoke_x11/` (semantic and operation contracts per facet, `live_*`, `*_live`, RandR dummy harness, pointer, wake, read cache, operation trace, root reads, plus `debug_inspection_live.rs` and `xfwm4_factory_live.rs`) against a real X server and xfwm4 |
| `smoke_x11_pick.rs` | Tier 4: `live_pick` and `live_pick_keyboard`, in their own process because the pick needs the pointer and stacking order to itself |
| `smoke_x11_wm_restart.rs` | Tier 4: replaces the running `xfwm4`, so it stays its own binary and runs last |

## Subdirectories
| Directory | Purpose |
|---|---|
| `smoke_x11/` | Modules of the `smoke_x11` target |
| `contract/` | Modules of the `contract` target |
| `common/` | Shared helpers of the live tests (see `common/AGENTS.md`) |
| `support_live/` | Decoration fixture shared by two live suites (see `support_live/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Never run a live suite on the user's display; use the isolated harness (the `x11` live session; `x11-dummy` for the RandR dummy tests, run with `-- --ignored`).
- A live test waits for the state it needs up to a deadline and reports what it last saw; it never sleeps a fixed time for xfwm4.
- Test fixtures stay here; the scripted X server is in `src/scripted_x.rs` behind `test-doubles`, which `dependency_rules` keeps out of every shipped build.

### Testing Requirements
- Pure: `cargo nextest run --locked -p tessera-backend-x11 --test x11_behavior`
- Live: `cargo nextest run --locked -p tessera-backend-x11 --test contract --test smoke_x11 --run-ignored only` inside the `x11` live session (a module filter such as `xfwm4_semantic_contract::` narrows it).
- RandR dummy: `cargo nextest run --locked -p tessera-backend-x11 --test smoke_x11 randr_dummy --run-ignored only` inside the `x11-dummy` live session.

### Common Patterns
Each test target declares `mod common;` once at its root and its modules `use crate::common;`; the live-session guard comes from `tessera-backend-test-support` through `common/test_env.rs`.

## Dependencies

### Internal
`tessera-backend`, `tessera-backend-test-support`, `tessera-backend-x11` (with `test-hooks`), `tessera-core`.

### External
`x11rb` (with `res`), `gio` (`wake_fd_live.rs`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

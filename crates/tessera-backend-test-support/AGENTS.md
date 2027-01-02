# tessera-backend-test-support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-backend-test-support` is the dev-only shared test support for backend ports and adapters (`publish = false`). It holds the semantic contract suite every adapter must pass, the conformance kit, reference fakes, the controllable `FakeClock`, the live-session guard and the runner for `harness = false` native test binaries. Only test code uses it: crates list it under `[dev-dependencies]`, and `tessera-app-test-support` and `tessera-ui-test-support` as a normal dependency.

## Main files

| File | Responsibility |
|---|---|
| `src/lib.rs` | Module list: `clock`, `contract`, `fake_backend`, `inspection`, `live_session`, `own_windows`, `pick`, `pointer`, `query_hook`, `runner`, `kwin_settings` (Linux), `windows_live` (Windows); re-exports `assert_eq`/`assert_ne` of `pretty_assertions` |
| `src/clock.rs` | `FakeClock`: controllable monotonic clock for deterministic tests |
| `src/live_session.rs` | Guards of the live tests: a test names the harness profiles it accepts; a run without the harness or tool is reported as not run (`unrun_line`, `require_profile`, `tool_required`) |
| `src/runner.rs` | `run_cases`: shared runner of the `harness = false` native binaries that need the process main thread |
| `src/contract/` | The shared adapter contract suite and its fakes |
| `Cargo.toml` | Package manifest (`publish = false`) |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Clock, live-session guard, runner, contract module (see `src/AGENTS.md`) |

## Owns

- The adapter-neutral semantic contract cases (`src/contract/`), the conformance kit (`ConformanceHarness`, `run`), `FakeClock`, the live-session guard and the native-test runner.
- Allowed dependencies: `tessera-backend`, `tessera-core`, `pretty_assertions`, `serde_json`, `strum`, `thiserror`, and `windows` on Windows.

## Must not

- Be a normal dependency of a production crate; use it from `[dev-dependencies]` only.
- Depend on or name a concrete adapter or the compositor bridge (adapter doubles live in each adapter crate behind its `test-doubles` feature), talk to an OS or window manager outside the helpers for live sessions, or read source text as a test input.
- Weaken a contract case to make one adapter pass.

## Where new code goes

| Change | Target location |
|---|---|
| A semantic rule every adapter must obey | `src/contract/` (one file per capability area, listed in `src/contract/cases.rs`) |
| A fake shared by several test binaries | `src/contract/fakes.rs` |
| A guard or runner for live or main-thread tests | `src/live_session.rs`, `src/runner.rs` |
| A test of one adapter | that adapter's `tests/` |

## Testing & Focal Command

- The suite is exercised by `tessera-backend` and by each adapter's `backend_conformance` test.
- **Focal command:** `cargo nextest run --locked -p tessera-backend --all-targets`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

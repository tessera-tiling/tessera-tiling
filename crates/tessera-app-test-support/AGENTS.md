# tessera-app-test-support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Responsibility

`tessera-app-test-support` is the dev-only shared test support for application-level behaviour tests (`publish = false`). It re-exports `assert_eq` and `assert_ne` from `pretty_assertions` and holds the shared harness of the `tessera-app` integration tests.

## Main files

| File | Responsibility |
|---|---|
| `src/harness.rs` | The shared `tessera-app` test harness: drivers, decorators, fixtures, CLI and log capture; `harness::unix` holds the Unix and live-session helpers |
| `src/launcher.rs` | `FakeLauncher` and `assert_launcher_contract` for the `tessera_core::saved_session::Launcher` port |
| `src/lib.rs` | Re-exports `pretty_assertions::{assert_eq, assert_ne}` |
| `src/sync_folder.rs` | `FakeSyncFolder`: the in-memory `SyncFolder` fake |
| `Cargo.toml` | Package manifest; `publish = false` |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | The library sources (see `src/AGENTS.md`) |

## Owns

- Assertion helpers, fakes and the harness shared by application tests.
- It may depend on `tessera-app` and on the adapter and test-support crates its live helpers drive.

## Must not

- Be a normal dependency of a production crate; use it from `[dev-dependencies]` only.
- Read `CARGO_BIN_EXE_*` or `CARGO_TARGET_TMPDIR` itself: a test binary passes them in.

## Where new code goes

| Change | Target location |
|---|---|
| A helper shared by several `tessera-app` test binaries | `src/harness/`, or `src/harness/unix/` when it needs Unix |
| A helper used by one test | that test's own file |

## Testing & Focal Command

- **Focal command:** `cargo nextest run --locked -p tessera-app -p tessera-app-test-support`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

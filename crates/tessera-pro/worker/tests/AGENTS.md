# crates/tessera-pro/worker/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of `tessera-worker`, split into three test binaries, one per area, plus shared fixtures. Each binary is a folder with a `main.rs` that declares its modules and includes only the support files it uses by `#[path]`.

## Subdirectories
| Directory | Purpose |
|---|---|
| `engine/` | Test target `engine`: drives `LayoutEngine` directly, without a sidecar process, for evaluation, limits, timeouts and error recovery |
| `service/` | Test target `service`: `CustomLayoutService` against the real sidecar (see `service/AGENTS.md`) |
| `sandbox/` | Test target `sandbox`: OS sandbox and environment scrubbing (see `sandbox/AGENTS.md`) |
| `support/` | Fixtures shared by the `engine` and `service` test binaries. Not a test target: each binary includes the files it needs with `#[path = "../support/<file>.rs"]` |

## For AI Agents

### Working In This Directory
- A new test goes in a module of one of the three binaries and is declared in that binary's `main.rs`. Do not add a top-level `tests/<name>.rs`.
- `engine/`: `sidecar` is a default feature; only some files that use `LayoutEngine` carry `#![cfg(feature = "sidecar")]`. Keep deadlines short only in tests whose subject is the timeout.
- `support/`: Include a helper only from the binaries that use it so `allow(dead_code)` is never needed. Do not add a `tests/support.rs` target.

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --test engine`, `--test service`, `--test sandbox`.

### Common Patterns
`main.rs` files use `#[path = "../support/<file>.rs"] mod <file>;` so unused helpers are never compiled and `allow(dead_code)` is not needed.

## Dependencies

### Internal
`tessera-worker`, `tessera-protocol`, `tessera-core`.

### External
`serde_json`, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-pro/tessera-worker/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Integration tests of `tessera-worker`, split into three test binaries, one per area, plus shared fixtures. Each binary is a folder with a `main.rs` that declares its modules and includes only the support files it uses by `#[path]`.

## Subdirectories
| Directory | Purpose |
|---|---|
| `engine/` | Test target `engine`: QuickJS evaluation, limits, timeouts and error recovery (see `engine/AGENTS.md`) |
| `service/` | Test target `service`: `CustomLayoutService` against the real sidecar (see `service/AGENTS.md`) |
| `sandbox/` | Test target `sandbox`: OS sandbox and environment scrubbing (see `sandbox/AGENTS.md`) |
| `support/` | Shared builders, request helper and service helper (see `support/AGENTS.md`) |

## For AI Agents

### Working In This Directory
A new test goes in a module of one of the three binaries and is declared in that binary's `main.rs`. Do not add a top-level `tests/<name>.rs`.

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

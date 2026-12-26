# crates/tessera-pro/worker/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Source of the `tessera-worker` library and of the `tessera-layout-worker` sidecar binary (`main.rs`, built with the `sidecar` feature). The library side holds the parent-process client (`CustomLayoutService`), the wire-to-`Placement` mapping and the sandbox entry points; the sidecar side holds the QuickJS engine and the OS hardening it applies before reading any request.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `CustomLayoutError`, `SandboxRefusal`, `apply_sandbox`, `MAX_SOURCE_BYTES`, `WORKER_PROGRAM_ENV`, `sanitize_diagnostic`; module list and re-exports. |
| `main.rs` | Sidecar entry point: reads framed `LayoutRequest`s on stdin, writes framed responses on stdout, exits after reporting a deadline miss. |
| `evaluator.rs` | `LayoutEvaluator` trait and `UnavailableEvaluator`: the boundary the parent uses for custom layout evaluation. |
| `client.rs` | `CustomLayoutService`: starts the sidecar, sets deadlines and applies the circuit breaker. |
| `engine.rs` | `LayoutEngine`, `JS_HEAP_LIMIT`, `JS_STACK_LIMIT`: the QuickJS session that evaluates a request. |
| `hardening.rs` | `HardeningReport`, `HardeningError`, and one `apply()` per OS. |
| `mapping.rs` | `placements`: validated wire frames to `Placement`. |
| `geometry.rs` | `screen_rect`: wire `Frame` to `Rect`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `client/` | Sidecar lifecycle, command, exchange and stderr reporting (see `client/AGENTS.md`) |
| `engine/` | QuickJS prelude, sandbox and validation (see `engine/AGENTS.md`) |
| `hardening/` | Landlock, seccomp, x32 guard and macOS Seatbelt (see `hardening/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- `#![deny(unsafe_code)]` and the `disallowed_methods` lint apply (see the charter); never read `std::env` here.
- Platform `cfg` is allowed only in the seams the charter lists: `lib.rs`, `hardening.rs`, `hardening/seccomp.rs`.
- Code behind the `sidecar` feature (`engine`, `hardening`, `main.rs`) is the only code that may use `rquickjs`, `landlock`, `libc` or `seccompiler`.
- Wire types come from `tessera-protocol`; do not redefine them here.

### Testing Requirements
`cargo nextest run --locked -p tessera-worker` runs the unit tests in `client/tests.rs`, `client/tests_stderr.rs` and the `#[cfg(test)]` modules beside the code (`lib.rs`, `main.rs`, `evaluator.rs` and others), plus the integration binaries in `../tests/`.

### Common Patterns
- Modules start with a `//!` doc stating their boundary.
- Failures are typed (`CustomLayoutError`, `SandboxRefusal`, `HardeningError`), never `String`.

## Dependencies

### Internal
`tessera-logfile` (`LogTee`, the sidecar log), `tessera-core` (`geometry::Rect`, `layout::Placement`, `model::IdentityField`, `backoff`, `text::sanitize_text`), `tessera-protocol` (request, response and sidecar frame helpers).

### External
`rquickjs`, `serde`, `serde_json`, `thiserror`, `tracing`, `tracing-subscriber`; on Linux `landlock`, `libc`, `seccompiler`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# tessera-worker

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-worker` runs user JavaScript layout scripts safely, outside the main process. It provides the `tessera-layout-worker` sidecar binary (QuickJS through `rquickjs`, with OS sandboxing and resource limits) and `CustomLayoutService`, the parent-side client that starts, talks to, and restarts the sidecar. It also maps validated wire frames to `tessera_core::layout::Placement`. It does not define the wire types (`tessera-protocol`), the tiling policy (`tessera-core`), or any configuration or UI.

## Main files

| File | Responsibility |
|---|---|
| `src/lib.rs` | `CustomLayoutError`, `SandboxRefusal`, `apply_sandbox`, `MAX_SOURCE_BYTES`, `WORKER_PROGRAM_ENV`, and `sanitize_diagnostic` (cleans script-controlled text before it is shown). |
| `Cargo.toml` | The `sidecar` feature, the `tessera-layout-worker` binary and dependencies; license Elastic-2.0. |
| `src/main.rs` | Sidecar entry point: serves framed layout requests over stdin and stdout. |
| `src/client.rs` | `CustomLayoutService`: sidecar lifecycle, deadlines, and circuit breaker. |
| `src/client/command.rs` | Builds the command that starts the sidecar (`worker_command`). |
| `src/client/exchange.rs` | One request and response round trip with a live worker. |
| `src/client/stderr.rs` | Reports the worker's stderr stream. |
| `src/engine.rs` | `LayoutEngine`: the QuickJS session that evaluates a request. |
| `src/engine/sandbox.rs` | The QuickJS sandbox: prelude, runtime, context, and memory and time limits. |
| `src/engine/validate.rs` | Checks on the request before it reaches the script and on the script output. |
| `src/hardening.rs` | `HardeningReport`, `HardeningError`, and `apply()` per OS. |
| `src/hardening/landlock.rs`, `seccomp.rs`, `x32_guard.rs` | Linux Landlock ruleset, seccomp-BPF deny-list, and x32 ABI guard. |
| `src/hardening/macos.rs` | macOS Seatbelt profile. |
| `src/mapping.rs` | `placements`: turns validated wire frames into `Placement`, and worker problems into typed errors. |
| `src/geometry.rs` | `screen_rect`: decodes one wire `Frame` into a `Rect`. |
| `tests/engine/`, `tests/service/`, `tests/sandbox/` | Integration tests: QuickJS evaluation and limits, the client against the real sidecar, and the OS sandbox. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Sidecar binary, client, QuickJS engine and OS hardening (see `src/AGENTS.md`) |
| `tests/` | Integration test binaries `engine`, `service` and `sandbox`, plus shared fixtures (see `tests/AGENTS.md`) |

## 2. Owns

- **Key modules:**
  - `main` (`sidecar` feature): standalone `tessera-layout-worker` subprocess entrypoint.
  - `lib`: `apply_sandbox`, `SandboxRefusal`, `CustomLayoutError`, `MAX_SOURCE_BYTES` (1 MiB), and `WORKER_PROGRAM_ENV`.
  - `client`: `CustomLayoutService`, `worker_command`, subprocess lifecycle, environment scrubbing, length-prefixed pipe exchange, and circuit-breaker recovery.
  - `engine` (`engine.rs`, `engine/sandbox.rs`, `engine/validate.rs`, `sidecar` feature): QuickJS runtime setup, heap/stack/interrupt limits, sandboxed JS globals, and request/response validation.
  - `hardening` (`hardening.rs` root with `hardening/landlock.rs`, `seccomp.rs` and `x32_guard.rs` on Linux, `hardening/macos.rs` on macOS, `sidecar` feature): shared `HardeningReport` and `HardeningError`, one `apply()` per OS; Landlock, seccomp-BPF, `PR_SET_NO_NEW_PRIVS`, and macOS Seatbelt sandboxing.
  - `mapping`, `geometry`: `placements` conversion from validated wire frames into `tessera_core::layout::Placement`.
  - `sanitize_diagnostic` (`src/lib.rs`) cleans script-controlled text.
- **Invariants:**
  - Enforces `#![deny(unsafe_code)]` and `#![cfg_attr(not(test), deny(clippy::disallowed_methods))]`.
  - The only crate in the workspace allowed to depend on `rquickjs` (`sidecar` feature).
  - Never executes user JavaScript inside the main `tessera` process.
  - On Linux and macOS establishes mandatory OS sandboxing (`apply_sandbox`) before reading requests (Windows has no sandbox yet: `apply_sandbox` returns `Ok` without confining): zero filesystem access, zero network access, and scrubbed environment variables. If sandboxing fails, the worker refuses to evaluate scripts (`LayoutErrorCode::SandboxUnavailable`).
  - Kills and replaces any worker subprocess that misses its wall-clock deadline so a runaway script cannot block the daemon loop.
- **Allowed dependencies:**
  - Workspace: `tessera-core`, `tessera-logfile` (the sidecar log), `tessera-protocol`.
  - External: `rquickjs` (optional, `sidecar` feature), `serde`, `serde_json`, `thiserror`, `tracing`, `tracing-subscriber`.
  - Target Linux (`sidecar` feature): `landlock`, `libc`, `seccompiler`.
  - Dev-dependencies: `tempfile`.

## 3. Must not

- Depend on `tessera-backend*`, `tessera-config`, `tessera-settings`, `tessera-i18n`, `tessera-ui*`, `tessera-mcp`, `tessera-app`, `tokio`, GUI toolkits, or display-server crates.
- Expose filesystem, environment, subprocess, or network APIs to QuickJS contexts.
- Read process environment variables (`std::env::var`, `var_os`, `vars`, `vars_os`, `home_dir`) in production code. `tessera-app/src/platform.rs` reads the environment and passes paths down.
- Add platform `cfg` attributes outside the sandbox seams recorded in this charter (`src/lib.rs`, `src/hardening.rs` and `src/hardening/seccomp.rs`).

## 4. Error Model

- **Error types (all derive `thiserror::Error`):**
  - `CustomLayoutError` (`src/lib.rs`)
  - `SandboxRefusal` (`src/lib.rs`, `sidecar` feature)
  - `HardeningError` (`src/hardening.rs`, `sidecar` feature; variants per OS)
- **Conversion rules:**
  - The sidecar maps `SandboxRefusal` and script or validation failures into `tessera_protocol::LayoutProblem` (`LayoutErrorCode`).
  - `CustomLayoutService` maps wire problems and I/O failures into `CustomLayoutError`.
  - `tessera-pro` converts `CustomLayoutError` into `CustomLayoutFailure` and then into `AppError`, with a Pro catalog message.
- **Bans:** Never define or return `AppError`, never return `Result<_, String>`, and never hand-write `Display` or `std::error::Error` for an error type; the reviewer checks this in the diff.

## 5. Where new code goes

| Change | Target location |
|---|---|
| QuickJS runtime limits, globals, or JS evaluation | `crates/tessera-pro/worker/src/engine/` |
| Linux Landlock/seccomp or macOS Seatbelt sandbox rules | `crates/tessera-pro/worker/src/hardening/` (`landlock.rs`, `seccomp.rs`, `x32_guard.rs`, `macos.rs`) |
| Subprocess spawn, pipe exchange, or circuit breaker | `crates/tessera-pro/worker/src/client/` |
| Wire-to-`Placement` mapping and finite/positive checks | `crates/tessera-pro/worker/src/mapping.rs` and `src/geometry.rs` |
| Wire frame or DTO definition | `crates/tessera-pro/protocol` |
| Pure tiling layout math or `BackoffPolicy` | `crates/tessera-core` |

## 6. Testing & Focal Command

- Write behavioural tests in `crates/tessera-pro/worker/tests/` covering script evaluation, heap/stack/timeout enforcement, circuit-breaker recovery, environment scrubbing, and OS sandbox refusal.
- Integration tests live in three binaries, one per area: `tests/engine/` (QuickJS evaluation, limits, timeouts, error recovery), `tests/service/` (`CustomLayoutService` against the real sidecar) and `tests/sandbox/` (OS sandbox and environment scrubbing). A new test goes in a module of one of them. Shared fixtures are in `tests/support/`; each `main.rs` includes by `#[path]` only the files it uses, so `allow(dead_code)` is never needed.
- Do not use fixed `thread::sleep` calls to wait for backoff windows, and do not duplicate `tessera-protocol` serde round-trip tests here.
- Test only Tessera application behaviour. Never invoke external Node/npm tools, grep Rust source files, or check host kernel build files.
- **Focal command:** `cargo nextest run --locked -p tessera-worker` (or `cargo nextest run --locked -p tessera-worker --test engine`, `--test service` or `--test sandbox`; add a module name after `--` to narrow it).

## 7. Known deviations

- `tests/service/exit_and_circuit.rs` and `tests/service/contract_parity.rs` both test the circuit-breaker behavior, with timing-based deadlines.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

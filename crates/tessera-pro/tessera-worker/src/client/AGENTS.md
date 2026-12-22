# crates/tessera-pro/tessera-worker/src/client

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The parent-side client that keeps one `tessera-layout-worker` sidecar alive and talks to it over the length-prefixed JSON pipe: spawn, deadlines, discarding a failed worker, and the circuit breaker.

## Key Files
| File | Description |
|---|---|
| `../client.rs` | `CustomLayoutService`: sidecar lifecycle, deadlines and circuit breaker. |
| `command.rs` | `worker_command`: builds the sidecar command with a scrubbed environment. |
| `exchange.rs` | One request/response round trip with a live worker. |
| `stderr.rs` | Reports the worker's stderr one line per event (`STDERR_LINE_CAP` bytes per line). |
| `tests.rs` | Unit tests of the client (for example discarding a poisoned exchange). |
| `tests_stderr.rs` | Unit tests of the stderr reporter. |

## For AI Agents

### Working In This Directory
- The sidecar receives only a scrubbed environment (see `tests/sandbox/environment/`); keep `worker_command` the single place that builds the command.
- A worker that misses its deadline is killed and replaced; do not add waits on a live worker without a deadline.
- No `std::env` reads; the program path comes from the caller (`CustomLayoutService::with_program`).

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --lib client` for the unit tests; `cargo nextest run --locked -p tessera-worker --test service` against the real sidecar.

### Common Patterns
Submodules are private (`mod command; mod exchange; mod stderr;`) and expose `pub(super)` items to `../client.rs`.

## Dependencies

### Internal
`tessera-protocol` (`PROTOCOL_VERSION`, `write_sidecar_frame`, `LayoutResponse`, `LayoutErrorCode`), `tessera-core` backoff types.

### External
`std` process, thread and channel APIs; `tracing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

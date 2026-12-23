# crates/tessera-pro/tessera-worker/tests/service

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test target `service`: `CustomLayoutService` against the real `tessera-layout-worker` binary (`env!("CARGO_BIN_EXE_tessera-layout-worker")`), covering contracts, concurrency, limits and recovery.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Declares the modules; includes `builders.rs`, `request.rs` and `service.rs` from `../support/`. |
| `custom_layout.rs`, `custom_layout_extended.rs` | Behaviour of custom layouts through the protocol, out-of-bounds geometry rejection, state persistence. |
| `concurrency.rs` | Concurrent requests on one service; a deadline miss does not disturb another service. |
| `contract_parity.rs` | Regression tests that exercise the real sidecar, including backoff cooldown. |
| `exit_and_circuit.rs` | Sidecar exits after a deadline miss; a script rejection resets the infrastructure-failure count (unix, `sidecar`). |
| `runtime_contract.rs` | What the caller observes when a script throws, determinism, bridge tamper resistance. |
| `limits.rs` | Limits checked below the typed client over the raw pipe. |
| `protocol_channel.rs` | A failing worker reports on stderr and keeps stdout clean. |
| `stderr.rs` | The client reports every worker stderr line in the parent log (unix). |
| `gc.rs` | Churn of window add/remove payloads. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `fixtures/` | Script fixture data (`two-columns.js`) |

## For AI Agents

### Working In This Directory
Avoid fixed `thread::sleep` for backoff windows. `exit_and_circuit.rs` and `contract_parity.rs` both test circuit-breaker behaviour with timing deadlines (a charter-recorded deviation).

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --test service` (add a module name after `--`).

### Common Patterns
`service()` from `support/service.rs` builds the client; requests come from `make_eval_request`.

## Dependencies

### Internal
`tessera_worker` (`CustomLayoutService`, `placements`, `CustomLayoutError`), `tessera-protocol`, `tessera-core` (`backoff::BASE_COOLDOWN`).

### External
`serde_json`, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

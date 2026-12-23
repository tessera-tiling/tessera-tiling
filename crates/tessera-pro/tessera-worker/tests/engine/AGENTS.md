# crates/tessera-pro/tessera-worker/tests/engine

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test target `engine`: drives `LayoutEngine` directly, without a sidecar process, for evaluation, limits, timeouts and error recovery.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Declares the modules; includes `builders.rs` and `request.rs` from `../support/`. |
| `evaluation.rs` | Window identity reaches the script; response parity with the protocol. |
| `boundaries.rs` | Exact boundaries of request and result limits, both sides of each. |
| `error_recovery.rs` | A failed evaluation does not prevent the next valid one. |
| `memory.rs` | Heap limit enforcement; out-of-memory does not crash the host. |
| `timeout.rs` | Infinite loops end within the deadline with `DeadlineExceeded`; the session recovers. |
| `sandbox_contract.rs` | No ambient host globals (process, filesystem, network, module loaders) in scripts. |

## For AI Agents

### Working In This Directory
Tests are gated with `#![cfg(feature = "sidecar")]` where they use `LayoutEngine`. Keep deadlines short only in tests whose subject is the timeout.

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --test engine` (add a module name after `--` to narrow it).

### Common Patterns
Build requests with `builders` and `request::make_eval_request`; assert on typed `LayoutErrorCode` values.

## Dependencies

### Internal
`tessera_worker::engine::LayoutEngine`, `tessera-protocol`.

### External
`serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

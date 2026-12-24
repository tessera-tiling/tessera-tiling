# crates/tessera-backend/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The whole backend port: capability declarations, atomic facet traits, the request-observe-judge driver, the asynchronous frame confirmation engine, the event queue and gate, the session contract, and the shared timing, limits and tracing rules every adapter obeys. It names no concrete adapter and talks to no OS.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list, crate lints (`#![forbid(unsafe_code)]`, `clippy::disallowed_methods` denied outside tests) and public re-exports |
| `capabilities.rs` | Root of `capabilities/`: re-exports, `OutputEnumerationGate` and the output version gates |
| `events.rs` | `BackendEvent`, `DropTarget`, `SessionInvalidation`, `TrustWatch` (children in `events/`) |
| `facets.rs` | Root of `facets/`: `RequestStatus` and the facet re-exports |
| `driver.rs` | `drive`: template for synchronous mutating operations (one write, one reread) |
| `confirm.rs` | Confirmation engine for asynchronous frame requests (`FrameRequestLedger`, `Observation`); the ledger is in `confirm/ledger.rs` |
| `operation.rs` | `OperationResult`, `OperationId`, `DiagnosticCode`, `Clock`, `SystemClock` |
| `error.rs`, `classify.rs` | `BackendError` and its reasons; `ErrorClass` for every error type |
| `registry.rs` | Selection types: `BackendFactory`, `BackendSlug`, `SessionFacts`, `Probe`; `BackendRegistry` is in `registry/backend_registry.rs` |
| `session.rs` | `SessionDriver` and the selected `BackendSession` (children in `session/`) |
| `tracker.rs` | `TopLevelTracker` and `Heartbeat` window bookkeeping and resync timing |
| `pipeline.rs` | The one event pipeline of a session: numbering, backlog, loss, resync, epoch |
| `snapshot_cache.rs`, `inventory.rs` | Event-invalidated `SnapshotCache`; `inventory_events` differ |
| `monitor_identity.rs` | `EdidIdentity`, `parse_edid`, `OutputHandle`, and `output_storage_keys`, the only composer of monitor keys |
| `inspection.rs` | Neutral debug models and `group_apps` |
| `endpoint.rs`, `link.rs`, `integration.rs`, `package.rs`, `ipc_trust.rs` | Compositor-side integration lifecycle, link state, installable package and peer attestation contracts |
| `timing.rs`, `limits.rs`, `trace.rs` | Every backend duration; resource bounds; the logging contract |
| `desktop_name.rs` | Linux `.desktop` localized application name (Linux only) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `capabilities/` | `BackendOperation`, `OperationSet`, `CapabilityReport` (see `capabilities/AGENTS.md`) |
| `events/` | `BackendEvent`, bounded queue, gate, drag and drop tracking (see `events/AGENTS.md`) |
| `facets/` | One file per atomic capability trait and the inventory types (see `facets/AGENTS.md`) |
| `session/` | Facet table and `BackendSession` lifecycle (see `session/AGENTS.md`) |
| `wake/` | Wake pipe and the Windows wake descriptor (see `wake/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Read `../AGENTS.md` first; its "Must not" list is binding. No concrete adapter names, no compiled-in backend list, no `std::env`, no OS handle in a signature.
- A durations or bound shared by adapters goes in `timing.rs` or `limits.rs`, not in the adapter.
- Platform `cfg` is allowed only in the files the charter lists (`lib.rs`, `desktop_name.rs`, `session.rs`, `wake/`).
- A new `pub` item needs its re-export in `lib.rs`; a changed signature migrates every adapter in the same commit.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --all-targets`. Time moves with `FakeClock`, never `thread::sleep`.

### Common Patterns
- Atomic facet traits with an outcome enum; a missing facet is an explicit unsupported result.
- Pure state machines that hold no clock or OS handle and are fed observations (`events/drag.rs`, `tracker.rs`, `confirm.rs`).
- Errors are `thiserror` enums mapped to a stable `DiagnosticCode`.

## Dependencies

### Internal
`tessera-core` only.

### External
`thiserror`, `strum`, `tracing`, `freedesktop-desktop-entry` (Linux only).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

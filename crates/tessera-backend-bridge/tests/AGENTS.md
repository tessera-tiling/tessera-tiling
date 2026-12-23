# crates/tessera-backend-bridge/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Contract and behaviour tests of the shared bridge driver.

## Key Files
| File | Description |
|---|---|
| `contract/main.rs` | The `contract` target: the backend conformance kit (`ConformanceHarness`, `conformance::run`) over `BridgeSessionDriver` and an in-memory compositor |
| `contract/fake_compositor.rs` | The state-based fake `CompositorPlatform` and bridge client (here, not in `tessera-backend-test-support`, which depends on this crate) |
| `contract/bridge_limits.rs` | Bridge limits, operation table and fault mapping |

## Subdirectories
| Directory | Purpose |
|---|---|
| `contract/` | The `contract` target (see `contract/AGENTS.md`) |
| `src_units/` | The `src_units` target: module behaviour through the public API (see `src_units/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Drive the shared code through a fake `CompositorPlatform`; no sockets, no compositor.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-bridge --test contract --test src_units`

## Dependencies

### Internal
`tessera-backend-bridge`, `tessera-backend`, `tessera-backend-test-support` (the conformance kit).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

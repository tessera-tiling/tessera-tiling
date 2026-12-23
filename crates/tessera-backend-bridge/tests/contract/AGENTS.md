# crates/tessera-backend-bridge/tests/contract

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `contract` target: the backend conformance kit over `BridgeSessionDriver` and an in-memory compositor.

## Key Files
| File | Description |
|---|---|
| `main.rs` | `BridgeHarness`, the `ConformanceHarness` of the shared driver |
| `fake_compositor.rs` | State-based `FakeCompositor` and `FakeClient` |
| `bridge_limits.rs` | Bridge limits, operation table and fault mapping |

## For AI Agents

### Working In This Directory
- No sockets and no compositor.
- The fake stays here: `tessera-backend-test-support` depends on the bridge crate.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-bridge --test contract`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

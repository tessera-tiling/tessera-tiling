# crates/tessera-backend-bridge/tests/src_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The `src_units` target: behaviour of the crate modules through its public API.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules |
| `crate_root.rs` | Exact wire bytes and decoding of the shared wire types |
| `driver.rs` | The shared driver over the `FakePlatform` and `FakeClient` doubles: facets offered, epoch and operation id of a mutation, event drain, border refusal, late geometry reply |
| `session.rs` | Paged snapshot, epochs, resync gating, link loss and restart events |
| `transport.rs` | Reply settling, denials, commands sent and the pre-send geometry rules |

## For AI Agents

### Working In This Directory
- Use the hand-written doubles; open no socket.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-bridge --test src_units`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

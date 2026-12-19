# crates/tessera-backend-x11/src/client/batch

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Batched X11 reads of one tick: pipelined cookie bursts, a tick-scoped property read cache, and the transport abstraction that lets a fake stand in for the live connection.

## Key Files
| File | Description |
|---|---|
| `collect.rs` | Plans and sends one tick's requests as a burst |
| `read_cache.rs` | Per-window property cache kept across ticks, with a safety refresh (`tessera_core::ops::SAFETY_REFRESH`) |
| `transport.rs` | The transport a tick's requests travel on: live connection or a fake in tests |
| `tests.rs` | Declares the test modules in `tests/` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `tests/` | Unit tests of collection, cache and frames (see `tests/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Keep round-trips per tick constant; anything that reads a property goes through the cache or the batch, not a one-off request.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib batch`

## Dependencies

### Internal
Sibling `../ewmh` decoders, `tessera-backend`, `tessera-core`.

### External
`x11rb`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

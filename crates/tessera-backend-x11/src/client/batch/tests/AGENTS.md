# crates/tessera-backend-x11/src/client/batch/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Unit tests of the batch layer, declared by `../tests.rs` and compiled into the library test binary (`--lib`, no top-level `tests/<name>.rs`).

## Key Files
| File | Description |
|---|---|
| `collect.rs` | Burst planning and collection |
| `cached_reader.rs`, `read_cache.rs` | Read cache behaviour |
| `frames.rs` | Frame-extents reads |
| `inventory.rs` | Inventory over the batch |
| `live.rs` | A live tick costs a constant number of round trips (needs an X server) |

## For AI Agents

### Working In This Directory
`live.rs` needs a private X server; run it only inside the isolated display harness.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --lib batch`

## Dependencies

### Internal
Parent `batch` module.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-backend/src/wake

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Wake channels that let a background thread interrupt the session loop.

## Key Files
| File | Description |
|---|---|
| `../lib.rs` | Declares `wake` inline (`descriptor` under `cfg(windows)`, `pipe` under `cfg(unix)`) |
| `pipe.rs` | `WakePipe`, `WakeSender`, `DrainOutcome`: non-blocking self-pipe over `UnixStream::pair` shared by the compositor bridges, native observer and application wake channel |
| `descriptor.rs` | Windows `WakeDescriptor<'a>`: a borrowed kernel wait object that keeps `BorrowedHandle` out of the neutral signature |

## For AI Agents

### Working In This Directory
- Platform `cfg` is permitted only on the `wake` declarations in `../lib.rs`, `pipe.rs` and `descriptor.rs`, as the charter records.
- Drain bounds (`MAX_DRAIN_READS`, `WAKE_DRAIN_BUFFER_BYTES`) are defined in `../limits.rs` and re-exported by `pipe.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test contract wake_limits_contract::`

### Common Patterns
One owner for the non-blocking pipe and drain loop.

## Dependencies

### Internal
`../limits.rs`.

### External
`std` only.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

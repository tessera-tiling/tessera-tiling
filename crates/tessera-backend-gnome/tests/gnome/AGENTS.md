# crates/tessera-backend-gnome/tests/gnome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Contract and security tests of the GNOME Wayland integration crate, modules of the `contract` target rooted at `../contract.rs`.

## Key Files
| File | Description |
|---|---|
| `../contract.rs` | Target root; declares `support` and the modules |
| `handshake.rs` | Handshake, peer admission, connection loss |
| `snapshot.rs` | Snapshot paging, wire-frame validity, geometry reread |
| `events.rs` | Sequencing, interleaving, backlog bounds, invalidation |
| `state_ops.rs` | State operations applied only on observed state |
| `driver_cache.rs` | Snapshot cache and output listing |
| `probe_integrity.rs` | Probe from announced operations; extension integrity |
| `wake_fd.rs` | Wake descriptor signalled by the reader thread |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-gnome --test contract`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

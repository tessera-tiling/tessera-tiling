# crates/tessera-core/src/sync

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Submodules of `sync.rs`: configuration sync through a shared folder, as a port and pure values.

## Key Files
| File | Description |
|---|---|
| `folder.rs` | The `SyncFolder` port, `SyncFolderError`, machine id and path checks, and which file names this system can hold (`has_place`). An implementation writes only its own machine directory, writes the manifest last and follows no symlink. |
| `snapshot.rs` | `Manifest`, `FileDigest`, `next_generation` and the completeness check. |
| `merge.rs` | Merge of two machines; a conflict keeps the local value and records the remote one. |

## For AI Agents
- No filesystem access here.
- Tests: `cargo nextest run --locked -p tessera-core --test core_behavior` (`sync`, directory `../../tests/sync/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

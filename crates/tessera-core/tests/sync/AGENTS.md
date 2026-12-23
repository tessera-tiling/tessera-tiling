# crates/tessera-core/tests/sync

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Configuration folder sync behaviour.

## Key Files
| File | Description |
|---|---|
| `classification.rs` | The sync class of each key, unknown keys and pinning. |
| `merge.rs` | Every merge case of one key, edit clocks and conflicts. |
| `snapshot.rs` | Manifest wire format, digests, generations and completeness. |

## For AI Agents
- Modules are declared in `../sync.rs` with `#[path]`.
- `cargo nextest run --locked -p tessera-core --test core_behavior` (module `sync`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

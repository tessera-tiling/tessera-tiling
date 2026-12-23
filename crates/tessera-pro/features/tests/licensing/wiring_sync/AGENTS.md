# crates/tessera-pro/features/tests/licensing/wiring_sync

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Modules of `../wiring_sync.rs` for the cases where folder sync could lose data.

## Key Files
| File | Description |
|---|---|
| `format_1.rs` | Test helper, no tests: the merge, import and export of 1.0.0-alpha.2 (format 1), for the other modules |
| `losses.rs` | Sync keeps a value it could not read, an edit saved in an editor and the values of an active profile, and recovers from a lost file; bad input from another computer stops only itself |
| `mixed_versions.rs` | Three computers in any order, some on format 1, with real faults |
| `refused_names.rs` | A file with a name that Windows cannot hold stops nothing, is named on the page and is lost nowhere |

## For AI Agents
- `cargo nextest run --locked -p tessera-pro --test licensing -E 'test(/^wiring_sync::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

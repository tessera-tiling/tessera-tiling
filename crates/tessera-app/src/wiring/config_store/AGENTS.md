# crates/tessera-app/src/wiring/config_store

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Parts of `../config_store.rs`, the session's configuration file, the configuration in effect and the next write time, and its unit tests.

## Key Files
| File | Description |
|---|---|
| `monitors.rs` | The entries of the connected monitors, read under each of their names. |
| `fault.rs` | The pause while the settings file is broken, and its texts. |
| `floating.rs` | The removal of one floating rule and its undo. |
| `save_due.rs` | When the next write is due: the scheduled save, and the new try of a save that failed. |
| `tests.rs` | Unit tests included by `config_store.rs`. |

## For AI Agents

### Working In This Directory
Keep tests on the store's behavior (reads, writes, deferral), not on file layout.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::config_store`.

## Dependencies

### Internal
`super` (config store), `tessera_config`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

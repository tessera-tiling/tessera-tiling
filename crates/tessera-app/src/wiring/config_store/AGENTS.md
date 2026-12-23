# crates/tessera-app/src/wiring/config_store

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Unit tests for `../config_store.rs`, the session's configuration file, the configuration in effect and the next write time.

## Key Files
| File | Description |
|---|---|
| `monitors.rs` | The entries of the connected monitors, read under each of their names. |
| `tests.rs` | Unit tests included by `config_store.rs`. |

## For AI Agents

### Working In This Directory
Test-only directory; no production code. Keep tests on the store's behavior (reads, writes, deferral), not on file layout.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::config_store`.

## Dependencies

### Internal
`super` (config store), `tessera_config`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

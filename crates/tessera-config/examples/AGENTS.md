# crates/tessera-config/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Cargo example and the commented sample configuration shipped with the crate.

## Key Files
| File | Description |
|---|---|
| `generate_schema.rs` | Prints `tessera_config::json_schema()` (derived from `CONFIG_KEYS`) to stdout. |
| `tessera.yml` | Complete, commented example configuration; `tests/schema/example.rs` saves and reloads it. |

## For AI Agents

### Working In This Directory
- The committed `schema/tessera.schema.json` is exactly the output of `generate_schema`; regenerate it with `cargo run -p tessera-config --example generate_schema > crates/tessera-config/schema/tessera.schema.json` after changing `src/schema/keys/`.
- Keep `tessera.yml` valid against the key table in `src/schema/keys/`; the example is exercised by the `schema` test target.

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior schema::`

## Dependencies

### Internal
- `tessera-config` (`json_schema`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

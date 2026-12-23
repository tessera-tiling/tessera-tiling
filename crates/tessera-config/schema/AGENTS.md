# crates/tessera-config/schema

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Holds the committed JSON Schema of `tessera.yml`. It is generated output, kept in the repository because its `$id` is a published raw-GitHub URL.

## Key Files
| File | Description |
|---|---|
| `tessera.schema.json` | JSON Schema (draft 2020-12, `additionalProperties: true`) rendered from `CONFIG_KEYS`. |

## For AI Agents

### Working In This Directory
- Do not edit `tessera.schema.json` by hand. Regenerate it: `cargo run -p tessera-config --example generate_schema > crates/tessera-config/schema/tessera.schema.json`.
- The source of truth is the key table in `src/schema/keys/` and the renderer in `src/schema/json.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior schema::` (`schema_parity.rs` checks the schema against `CONFIG_KEYS`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

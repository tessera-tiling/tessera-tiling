# crates/tessera-config/tests/schema

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Test target `schema`: the key table `CONFIG_KEYS`, the JSON Schema, defaults and value validation stay consistent.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules. |
| `schema_parity.rs` | Schema parity and contract tests. |
| `default_roundtrip.rs` | The default configuration against the schema tables. |
| `key_defaults.rs` | YAML defaults in `CONFIG_KEYS` agree with the typed defaults. |
| `value_validation.rs` | Negative margins and padding, ratio bounds and unknown layout names are rejected. |
| `example.rs` | A commented hand-written configuration survives a save and reload. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior schema::`. After a key change, regenerate `crates/tessera-config/schema/tessera.schema.json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

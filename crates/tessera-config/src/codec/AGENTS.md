# crates/tessera-config/src/codec

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The YAML codec: decode a document into an `AppConfig` with its diagnostics, encode a configuration back into a document, and accept the loose spellings a user may write.

## Key Files
| File | Description |
|---|---|
| `decode.rs` | Decodes a document into an `AppConfig` and its diagnostics. |
| `encode.rs` | Encodes a configuration into a document and parses documents (`encode_config`). |
| `diagnostics.rs` | The load diagnostics each stored key can produce. |
| `visitors.rs` | Serde helpers that accept loose spellings. |
| `wire.rs` | Typed wire shapes of the `floating` key and its identity fields. |
| `retired.rs` | Renamed layout and shortcut spellings: they load as the new ones and are saved as the new ones. |

## For AI Agents

### Working In This Directory
- Decode problems are reported as diagnostics, not dropped; unknown keys stay in `AppConfig::extra`.
- Parsing uses `serde-saphyr`; do not use `serde_yaml`.

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior persistence::` and `cargo nextest run --locked -p tessera-config --test config_behavior windows_rules::`.

## Dependencies

### Internal
`crate::schema`, `crate::error`, `tessera-core`, `tessera-settings`.

### External
`serde`, `serde-saphyr`, `yaml-edit`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

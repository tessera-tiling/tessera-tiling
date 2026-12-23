# crates/tessera-config/src/schema

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The single source of truth for configuration keys (`CONFIG_KEYS`), validation of one raw value against its key, and the JSON Schema rendering.

## Key Files
| File | Description |
|---|---|
| `keys.rs` | Static key table `CONFIG_KEYS`, assembled from the `keys/` submodules. |
| `validate.rs` | Validation of one raw value against its `CONFIG_KEYS` entry. |
| `json.rs` | JSON Schema rendering of `CONFIG_KEYS`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `keys/` | Key definitions grouped by kind (see `keys/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- After changing a key, regenerate `../../schema/tessera.schema.json` (see `../../schema/AGENTS.md`).
- Defaults and numeric ranges come from `tessera-settings` and `tessera-core`; reference them, do not redefine.

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior schema::`

## Dependencies

### Internal
`tessera-settings`, `tessera-core`, `crate::raw`, `crate::error`.

### External
`serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

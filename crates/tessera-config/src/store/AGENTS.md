# crates/tessera-config/src/store

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Reading and writing the configuration file: load, save atomically, merge with an edit made outside the process, and edit the file in place so comments and unknown keys survive.

## Key Files
| File | Description |
|---|---|
| `../store.rs` | Module root and `merge_config`: three-way merge of a configuration with an outside edit. |
| `persistence.rs` | `load_config`, `save_config`, `save_with`, `SaveRequest`, `SessionSave`, `SavedSession`. |
| `config_text.rs` | `read_config_text`: the text of the file, asked again for a few milliseconds while another program replaces it. |
| `paths.rs` | Loading of the file at the path the caller resolved. |
| `preserve.rs` | Module root of the comment-preserving edit. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `preserve/` | In-place edit, alias handling and rendering carry-over (see `preserve/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- A save writes through a temporary file and replaces the target atomically (`tempfile`); never write the target directly.
- Paths are supplied by the caller; this crate does not choose them or read the environment.
- When to reload or save belongs to `tessera-app`.

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior persistence`

## Dependencies

### Internal
`crate::codec`, `crate::AppConfig`, `crate::ConfigDiagnostic`, `crate::ConfigError`, `crate::ConfigOverrides`.

### External
`tempfile`, `yaml-edit`, `serde`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

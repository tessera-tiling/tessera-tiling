# crates/tessera-config/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of `tessera-config`. Each topic directory has a `main.rs` and is one module of the `config_behavior` target.

## Key Files
| File | Description |
|---|---|
| `config_behavior.rs` | Root of the only test target: includes `support` and each topic `main.rs` as a module. |
| `sync_projection/main.rs` | Folder-sync projection, `shared.yml` codec and import apply. Module `sync_projection` of `config_behavior`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `bindings/` | Module `bindings` of the `config_behavior` target: shortcut bindings read from and written to the configuration |
| `persistence/` | Module `persistence` of the `config_behavior` target: load and save of the YAML file, comment and unknown-key preservation, atomic saves and save failures |
| `preferences/` | Module `preferences` of the `config_behavior` target: each typed preference key round-trips, malformed or unknown values are reported and kept, and saves write only what the user changed |
| `projection/` | Module `projection` of the `config_behavior` target: the stored configuration projected onto the pure core and converted to and from `tessera-settings` values |
| `schema/` | Module `schema` of the `config_behavior` target: the key table `CONFIG_KEYS`, the JSON Schema, defaults and value validation stay consistent |
| `windows_rules/` | Module `windows_rules` of the `config_behavior` target: window rules decoded from the configuration into core rules |
| `workspaces/` | Module `workspaces` of the `config_behavior` target: per-workspace and per-output layout storage and window-to-workspace assignments |
| `support/` | Shared fixtures for the `tessera-config` integration tests, including self-cleaning temporary directories |
| `fixtures/` | Static YAML and text inputs (`full-config.yml`, `unknown-keys.yml`, `default-bindings.txt`, `wm-defaults/`, ...) |

## For AI Agents

### Working In This Directory
- A new test goes into the module of its topic, not into a new top-level file.
- Use temporary directories (`tempfile`) and in-memory YAML; never the user's home directory.
- Test Tessera behaviour only, not source text or documentation.
- `support/`: Keep helpers generic across topics; topic-specific helpers stay in their topic directory.

### Testing Requirements
`cargo nextest run --locked -p tessera-config`; one topic: `cargo nextest run --locked -p tessera-config --test config_behavior <topic>::`.

## Dependencies

### Internal
`tessera-config`, `tessera-core`, `tessera-settings`, `tessera-i18n`.

### External
`tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

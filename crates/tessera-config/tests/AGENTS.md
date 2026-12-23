# crates/tessera-config/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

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
| `bindings/` | Default and overridden bindings, chord parsing, shortcut updates (see `bindings/AGENTS.md`) |
| `persistence/` | YAML round-trip, comment and unknown-key preservation, atomic and failed saves (see `persistence/AGENTS.md`) |
| `preferences/` | Typed preference keys (see `preferences/AGENTS.md`) |
| `projection/` | Configuration to core and `tessera-settings` conversion (see `projection/AGENTS.md`) |
| `schema/` | Schema parity, defaults, value validation (see `schema/AGENTS.md`) |
| `windows_rules/` | Floating rules, selectors, undo (see `windows_rules/AGENTS.md`) |
| `workspaces/` | Workspace layouts, output layouts, BSP splits, assignments (see `workspaces/AGENTS.md`) |
| `support/` | Shared fixtures (`mod.rs`, self-cleaning temporary directories) used through `mod support` (see `support/AGENTS.md`) |
| `fixtures/` | Static YAML and text inputs (`full-config.yml`, `unknown-keys.yml`, `default-bindings.txt`, `wm-defaults/`, ...) |

## For AI Agents

### Working In This Directory
- A new test goes into the module of its topic, not into a new top-level file.
- Use temporary directories (`tempfile`) and in-memory YAML; never the user's home directory.
- Test Tessera behaviour only, not source text or documentation.

### Testing Requirements
`cargo nextest run --locked -p tessera-config`; one topic: `cargo nextest run --locked -p tessera-config --test config_behavior <topic>::`.

## Dependencies

### Internal
`tessera-config`, `tessera-core`, `tessera-settings`, `tessera-i18n`.

### External
`tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

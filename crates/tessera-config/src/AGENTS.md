# crates/tessera-config/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Source of `tessera-config`: the YAML codec, the store (load, merge, atomic save, comment-preserving edit), the schema key table, and the conversions between the stored `AppConfig` and the neutral values of `tessera-settings` and `tessera-core`. The crate charter in `../AGENTS.md` lists responsibilities and prohibitions.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Crate root: `AppConfig`, extension key constants, public exports. |
| `error.rs` | `ConfigError`, `RowProblem`, `ValueError`, `ConfigDiagnostic` types. |
| `codec.rs` | Module root of the YAML codec. |
| `store.rs` | Module root of file reading and writing. |
| `schema.rs` | Key definitions and JSON Schema generator entry. |
| `raw.rs` | `RawValue`, the generic YAML value behind extensions and preferences. |
| `overrides.rs` | `ConfigOverrides`, the highest precedence layer. |
| `profiles.rs` | The `profiles` list decoded into `tessera-settings` profiles with per-entry diagnostics, and `AppConfig::with_profile`, the overlay between the file and the overrides. |
| `preferences.rs`, `settings.rs` | Typed preferences and conversion to and from `tessera-settings`. |
| `projection.rs` | Projection of the configuration onto core state, layout options, margins and window rules. |
| `bindings.rs` | Modifier groups and command overrides; `bindings/shortcuts.rs` holds the `AppConfig` shortcut accessors. |
| `session_files.rs` | Saved window session files (`list_sessions`, `read_session`, `write_session`, `rename_session`, `delete_session`): version check, size cap, atomic owner-only writes, a corrupt file never overwritten. |
| `sync.rs` | Folder-sync projection: Shared keys minus `sync-local-keys`, the `shared.yml` codec and `apply_shared`; imports the core `ConfigKey` as `SyncKey`. |
| `sync_state.rs` | `SyncState`: `settings.json`, `machine-id`, `base/`, `conflicts/` under `<state>/sync/`, written atomically. |
| `layouts.rs`, `windows_rules.rs` | Module roots of the layout and window-rule data. |
| `windows_rules/floating.rs` | Validated source templates for nested `floating` extensions. |
| `windows_rules/workspace_assignments.rs` | Window-to-workspace assignment rules (`WINDOW_WORKSPACES_KEY`). |
| `first_frames.rs` | Private record of the first window frames, for recovery |
| `monitor_arrangements.rs` | State of the arrangement for each set of monitors, on this computer only |
| `replace.rs` | Helper that replaces a file |
| `profiles/editor.rs` | Editor of the context profiles |

## Subdirectories
| Directory | Purpose |
|---|---|
| `codec/` | Decode, encode, diagnostics, serde visitors and wire shapes (see `codec/AGENTS.md`) |
| `store/` | Load, three-way merge, atomic save, path loading (see `store/AGENTS.md`) |
| `schema/` | Validation and JSON Schema rendering of `CONFIG_KEYS` (see `schema/AGENTS.md`) |
| `layouts/` | Presets, custom layout discovery, per-workspace layout memory (see `layouts/AGENTS.md`) |
| `windows_rules/` | Window rules stored in the configuration: `floating` templates, window-to-workspace assignments, and the undo of a floating-rule removal. Rules are converted to `tessera-core` rule values |

## For AI Agents

### Working In This Directory
- Charter rules apply: no `std::env` reads, no platform `cfg`, no `serde_yaml`, no direct write to the target file, no dropping of unknown keys or comments.
- Error types are `thiserror` enums; load problems are `ConfigDiagnostic` values with an `error-config-*` message id.
- A new preference follows the order in the charter's "Where new code goes".
- `windows_rules/`: Matching policy (identity, precedence) lives in `tessera-core::rules`; this directory only decodes, validates and stores. Per-rule `enabled` switch applies to both `floating` and `workspace-assignments`. Tests: `cargo nextest run --locked -p tessera-config --test config_behavior windows_rules::` and `--test config_behavior workspaces::` (`workspace_assignments.rs`).

### Testing Requirements
`cargo nextest run --locked -p tessera-config` (test targets are listed in `../tests/AGENTS.md`).

### Common Patterns
- Each topic has a module root file (`codec.rs`, `store.rs`, `layouts.rs`, ...) next to a directory of the same name.
- Public types re-exported from `lib.rs`; most submodules are `pub(crate)`.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-settings`.

### External
`serde`, `serde-saphyr`, `serde_json`, `yaml-edit`, `regex`, `strum`, `tempfile`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

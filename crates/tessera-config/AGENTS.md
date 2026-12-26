# tessera-config

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

**Mission:** Persistence adapter for the user YAML configuration (`tessera.yml`). It reads, validates, merges, projects and atomically writes `AppConfig` without losing comments or unknown fields.

Precedence: built-in defaults (`AppConfig::default`) < user YAML (`load_config`) < explicit overrides (`AppConfig::apply_overrides`).

It loads the file the caller names, keeps the user's comments and unknown keys, and saves atomically. It converts between the stored document and the neutral values of `tessera-settings` and `tessera-core`. It is not responsible for default values, tiling rules, path choice or when to reload or save.

## Main files

Paths are relative to `crates/tessera-config/`.

| File | Responsibility |
|---|---|
| `src/lib.rs` | Crate root: `AppConfig`, the extension key constants and the public exports. |
| `Cargo.toml` | Manifest; declares the one test target, `config_behavior`. |
| `src/error.rs` | `ConfigError`, `RowProblem` and `ValueError`. |
| `src/store/persistence.rs` | `load_config`, `save_config`, `save_with` and `SaveRequest`: YAML load and atomic save. |
| `src/store.rs`, `src/store/paths.rs` | Three-way merge with an outside edit (`merge_config`). Load of the file at the path the caller resolved. |
| `src/store/preserve.rs`, `src/store/preserve/` | Comment and unknown-key preserving edits of the parsed YAML document. |
| `src/codec.rs`, `src/codec/` | Decoding of stored values, loose spellings and the load diagnostics of each key. |
| `src/raw.rs` | Generic YAML value behind extensions and preference storage. |
| `src/schema.rs`, `src/schema/keys.rs`, `src/schema/json.rs`, `src/schema/validate.rs` | Key table `CONFIG_KEYS`, retired keys, JSON Schema rendering and per-key validation. |
| `src/session_files.rs` | Saved window session files, one JSON file per session: version check, size cap, atomic owner-only writes; an unreadable file is kept until a forced delete. |
| `src/sync.rs` | Folder-sync view of the file: the Shared keys minus `sync-local-keys` (`shared_keys`), the `shared.yml` codec (`encode_shared`, `decode_shared`) and the apply of an imported key set (`apply_shared`); key classes come from `tessera_core::sync`. |
| `src/sync_state.rs` | Local folder-sync state under `<state>/sync/`: `SyncSettings` in `settings.json`, the `machine-id`, the `base/` and `conflicts/` folders, `SyncStateError`; atomic writes. Never synced. |
| `src/overrides.rs` | Explicit caller overrides, the highest precedence layer. |
| `src/profiles.rs` | Context profiles: decoding of `profiles`, its diagnostics, and the overlay layered below the overrides. |
| `src/preferences.rs`, `src/settings.rs` | Typed preferences and conversion to and from `tessera-settings`. |
| `src/projection.rs` | Projection of the configuration onto core state, layout options, margins and window rules. |
| `src/bindings.rs`, `src/bindings/shortcuts.rs` | Shortcut modifier groups and command overrides. |
| `src/windows_rules/` | Floating rules (`floating.rs`), their undo (`src/windows_rules.rs`) and window-to-workspace assignments (`workspace_assignments.rs`). |
| `src/layouts/` | Custom layout script discovery (`src/layouts.rs`) and per-output, per-workspace layout memory (`workspace_layouts/`). |
| `examples/generate_schema.rs` | Prints the JSON Schema derived from `CONFIG_KEYS`. |
| `tests/` | One `config_behavior` test binary with a module per topic: `persistence`, `preferences`, `bindings`, `windows_rules`, `workspaces`, `projection`, `schema`, `sync_projection`, `first_frames`. `tests/support/mod.rs` holds shared fixtures. |
| `examples/tessera.yml` | Complete, commented example configuration; `tests/schema/example.rs` saves and reloads it. |
| `schema/tessera.schema.json` | JSON Schema (draft 2020-12, `additionalProperties: true`) rendered from `CONFIG_KEYS`. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Crate source: codec, store, schema, layouts, window rules, projection (see `src/AGENTS.md`) |
| `examples/` | Cargo example and the commented sample configuration shipped with the crate |
| `schema/` | Holds the committed JSON Schema of `tessera.yml`. It is generated output, kept in the repository because its `$id` is a published raw-GitHub URL |

## Owns

- YAML decoding (`serde-saphyr`) and surgical AST edits (`yaml-edit`) in `src/codec.rs`, `src/raw.rs` and `src/store/preserve.rs`.
- Schema tables, retired keys and `ConfigDiagnostic` emission in `src/schema.rs` and `src/schema/keys.rs`.
- File load and atomic temporary-file replacement (`tempfile`) in `src/store/persistence.rs` (`load_config`, `save_config`, `save_with`, `SaveRequest`), plus path helpers over caller-supplied directories in `src/store/paths.rs`.
- Bidirectional conversion between stored YAML (`AppConfig`) and `tessera-settings` (`Settings`, `Preferences`, `FloatingBundle`) or `tessera-core` projections in `src/preferences.rs`, `src/settings.rs`, `src/projection.rs`, `src/windows_rules/floating.rs`, `src/bindings.rs`, `src/layouts.rs`, `src/windows_rules/workspace_assignments.rs`, `src/layouts/workspace_layouts/` and `src/windows_rules.rs` (undo).
- Extension keys (`OUTPUT_LAYOUTS_KEY`, `WORKSPACE_LAYOUTS_KEY`, `WINDOW_WORKSPACES_KEY`) and round-trip preservation of unknown keys (`AppConfig::extra`, `AppConfig::unknown_layouts`). Defaults and numeric ranges live in `tessera-settings` and `tessera-core`. This crate references them.

## Must not

- Discard an unknown YAML field, comment or platform-only section during read-modify-write cycles.
- Write directly to the target config file without atomic replacement, or use `serde_yaml`.
- Read the process environment (`std::env::var`, `var_os`, `home_dir`) or hold platform `cfg` blocks.
- Decide runtime tiling, UI or backend policy. It stores and validates values without interpreting session behavior.
- Be a dependency of any core crate except `tessera-app`; of the Pro packages only `crates/tessera-pro/features` depends on it. UI crates edit the neutral values of `tessera-settings`, and backends receive projected values.
- Depend on `tessera-backend*`, `tessera-ui*` or `tessera-app`.

## Error model

- Every error type derives `thiserror::Error`: `ConfigError`, `RowProblem` and `ValueError` (`src/error.rs`), `ShortcutError` (`src/bindings.rs`), `InvalidReason` (`src/error.rs`), `ProfileError` (`src/profiles.rs`), `SessionFileError` (`src/session_files.rs`), `SyncStateError` (`src/sync_state.rs`), `Unaddressable` (`src/store/preserve/find.rs`), `MalformedExtension`, `LayoutReason` and `LayoutProblem` (`src/layouts/workspace_layouts.rs`).
- Non-fatal load problems emit `ConfigDiagnostic` values carrying a `tessera-i18n` message id (`error-config-*`), untranslated detail and Fluent arguments.
- `tessera-app` converts `ConfigError` into `AppError` at the composition root.

## Where new code goes

- A new preference: define the neutral type, default and bounds in `tessera-settings` first. Then add the key in `src/schema/keys.rs`, the typed field and conversion in `src/preferences.rs` and `src/settings.rs`, and update `tests/preferences/flags.rs` and `tests/schema/schema_parity.rs`. Read it through `AppConfig::preferences` or a typed accessor, never raw `extra`.
- A default that is also a tiling rule: keep the constant in `tessera-core` and reference it here.
- Config load, merge and atomic write mechanics: `src/store/persistence.rs`, `src/store.rs` (merge) and `src/store/preserve.rs`. When to reload or save belongs in `tessera-app`.
- `examples/`: The committed `schema/tessera.schema.json` is exactly the output of `generate_schema`; regenerate it with `cargo run -p tessera-config --example generate_schema > crates/tessera-config/schema/tessera.schema.json` after changing `src/schema/keys/`. Keep `tessera.yml` valid against the key table in `src/schema/keys/`; the example is exercised by the `schema` module of `config_behavior`. Tests: `cargo nextest run --locked -p tessera-config --test config_behavior schema::`
- `schema/`: Do not edit `tessera.schema.json` by hand. Regenerate it: `cargo run -p tessera-config --example generate_schema > crates/tessera-config/schema/tessera.schema.json`. The source of truth is the key table in `src/schema/keys/` and the renderer in `src/schema/json.rs`.

## Testing and focal command

- Integration tests in `crates/tessera-config/tests/` are one module per topic of the `config_behavior` binary (`tests/<topic>/main.rs` plus one module per concern): `persistence` (YAML round-trips, comment and unknown-key preservation, atomic and symlink-resolved saves, failed saves), `preferences`, `bindings`, `windows_rules`, `workspaces`, `projection` (`tessera-settings` and core conversion), `schema` (schema parity against `CONFIG_KEYS`, the JSON schema and the example) and `sync_projection` (folder-sync keys and the `shared.yml` codec). `first_frames.rs` covers the first-frames record. Shared fixtures live in `tests/support/mod.rs`. A new test goes into the module of its topic, not into a new top-level file.
- Test against temporary directories (`tempfile`) and in-memory YAML fixtures, never the user's home directory or host files.
- Focal command: `cargo nextest run --locked -p tessera-config`

## Allowed dependencies

- Workspace: `tessera-core`, `tessera-i18n`, `tessera-settings`
- External: `regex`, `serde`, `serde-saphyr`, `serde_json`, `strum`, `tempfile`, `thiserror`, `yaml-edit`

## Known deviations

None recorded.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

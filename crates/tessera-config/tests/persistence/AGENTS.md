# crates/tessera-config/tests/persistence

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Module `persistence` of the `config_behavior` target: load and save of the YAML file, comment and unknown-key preservation, atomic saves and save failures.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Module root; declares the modules. |
| `comment_preservation.rs` | A save keeps comments, order and spelling of the file it replaces. |
| `yaml_roundtrip_and_unknown_keys.rs`, `roundtrip_and_corrosion_resilience.rs` | Round-trip, unknown-key preservation and corrupt-file safety. |
| `config_compat.rs` | Configuration compatibility contract. |
| `config_paths.rs` | Loading never falls through after selecting an invalid source. |
| `diagnostic_ids_and_paths.rs` | Diagnostics name the right message id and file. |
| `persistence_edge_cases.rs`, `mutation_guards.rs` | Edge cases and behaviour guards of atomic persistence. |
| `save_failures.rs`, `preserve_save_safety.rs` | A failed save reports `ConfigError::Save` and leaves the file unchanged. |
| `save_snapshot.rs` | `save_with` writes from the text the caller observed and refuses to overwrite a newer edit. |
| `profiles.rs` | Profile decoding, per-profile diagnostics, preservation on save, and overlay layering. |
| `session_files.rs` | Saved session files: round trip, owner-only mode, version and size refusals, corrupt file kept, rename keeps unknown fields, forced delete. |
| `malformed_layout.rs`, `main_pane.rs` | Layout and main-pane memory in the stored file. |
| `extension_keys.rs` | Keys an extension owns (`presets`, `profiles`, sync keys) survive a core save unchanged. |
| `retired_layouts.rs` | A retired spelling loads as its replacement and the next save writes the new one. |
| `yaml_spellings.rs` | Which hand-written scalar spellings the parser accepts or refuses. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior persistence::`. Use `tempfile` directories only.

### Common Patterns
Fixtures from `tests/support/mod.rs` and `tests/fixtures/*.yml`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

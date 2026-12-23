# crates/tessera-config/tests/bindings

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Test target `bindings`: shortcut bindings read from and written to the configuration.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules. |
| `defaults.rs` | Default bindings: every default chord comes from the core table. |
| `set_bindings.rs` | Reading, overriding and replacing bindings; a malformed binding rejects only itself. |
| `shortcut_update.rs` | `AppConfig::set_shortcut` turns accelerators into command bindings. |
| `swap_screen.rs` | Numbered `swap-screen-N` bindings and YAML boolean words as keys. |
| `chord_parse.rs` | Bindings reach the shared chord parser and its typed error. |
| `wm_default_conflicts.rs` | No default chord equals a default chord of a supported window manager. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior bindings::`. Add new tests as a module declared in `main.rs`.

### Common Patterns
Shared fixtures through `tests/support/mod.rs`; data from `tests/fixtures/default-bindings.txt` and `tests/fixtures/wm-defaults/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

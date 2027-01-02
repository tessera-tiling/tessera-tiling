# crates/tessera-config/src/schema/keys

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The key definitions that make up `CONFIG_KEYS`, split by kind.

## Key Files
| File | Description |
|---|---|
| `preferences.rs` | The typed preference keys. |
| `settings.rs` | The decoded setting keys. |
| `bindings.rs` | Output layouts, modifier groups and the default command bindings. |
| `numbered.rs` | Numbered screen and workspace bindings and the tiling activation shortcuts. |

## For AI Agents

### Working In This Directory
- A new preference: define the neutral type, default and bound in `tessera-settings` first, then add the key here, the typed field in `src/preferences.rs` and `src/settings.rs`, and update `tests/preferences/flags.rs` and `tests/schema/schema_parity.rs`.
- Default YAML text here and the typed defaults must agree (`tests/schema/key_defaults.rs`).

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test config_behavior schema:: preferences:: bindings::`

## Dependencies

### Internal
`tessera-settings`, `tessera-core`, parent `schema` module.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

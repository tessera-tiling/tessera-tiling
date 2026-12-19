# crates/tessera-config/tests/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test target `preferences`: each typed preference key round-trips, malformed or unknown values are reported and kept, and saves write only what the user changed.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; declares the modules. |
| `flags.rs` | Flags and numbers: every typed key round-trips, malformed values reported. |
| `preference_saves.rs` | A preference save writes only what the user wrote or changed. |
| `unknown_choices.rs` | A choice value this build does not know behaves like an unset one. |
| `language.rs`, `language_preference.rs`, `locale_resolution_and_allowlist_contract.rs` | The `language` preference and locale resolution contract. |
| `active_layout.rs`, `hud_duration.rs`, `ui_style.rs`, `accent.rs`, `notification_style.rs`, `window_decorations.rs`, `mcp_preferences.rs` | One file per preference key. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-config --test preferences`. A new preference also needs entries in `flags.rs` and `../schema/schema_parity.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

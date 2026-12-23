# crates/tessera-ui/src/view_model/pages/areas

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
State of the "Areas and windows" page: which windows sit in which area, the filter and search, the selection, and the move with its undo.

## Key Files
| File | Description |
|---|---|
| `../areas.rs` | Module doc, `monitor_alternative`, `destination_unavailable` |
| `model.rs` | `AreaFilter`, `AreaWindow`, `AreaGroup` |
| `state.rs` | `AreasState` |
| `board.rs` | Board of area cards |
| `rows.rs` | Window rows |
| `plan.rs` | Move plan |
| `wording.rs` | Wording functions (`listed_windows`, `group_title`, `heading_text`); the message ids are the inline `text` module of `../areas.rs` |
| `tests.rs` | Unit test root: declares the modules in `tests/` |

## Subdirectories
| Directory | Purpose |
|---|---|
| `tests/` | Unit tests (see `tests/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- The page tree built from this state is in `src/preferences/pages/areas.rs` and `src/preferences/pages/areas_state.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --lib view_model::pages::areas`; `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_b) and test(/^pages_areas::/)) or (binary(=ui_c) and test(/^pages_areas_state::/)) or (binary(=ui_b) and test(/^preferences_areas::/))'`.

## Dependencies

### Internal
`crate::preferences` (`PreferencesModel`, `OpenWindowRow`), `tessera-core::layout`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

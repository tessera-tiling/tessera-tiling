# crates/tessera-settings/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Typed user preferences and their closed choices.

## Key Files
| File | Description |
|---|---|
| `../preferences.rs` | `Preferences`, `InvalidPreference` and its kinds. |
| `choices.rs` | `NotificationStyle`, `WindowDecorations`, `ThemePreference`, `McpMode` and the open value `UiStyle`. |
| `language.rs` | `LanguagePreference` and `LANGUAGE_AUTO`. |
| `overflow_policy.rs` | Configuration spelling of the overflow policy (`overflow_policy_key`). |

## For AI Agents

### Working In This Directory
A new closed choice is an enum in `choices.rs`; the stored YAML key and conversion are added in `tessera-config`, not here.

### Testing Requirements
`cargo nextest run --locked -p tessera-settings` (see `tests/language_preference.rs`, `tests/validation.rs`, `tests/theme_preference.rs`).

### Common Patterns
Choice enums derive `serde`; `Preferences::validate` returns `InvalidPreference` for a number outside its range.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n` (shipped locales for `LanguagePreference`).

### External
`serde`, `strum`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

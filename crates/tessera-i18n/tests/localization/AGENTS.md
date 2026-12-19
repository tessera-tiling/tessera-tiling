# crates/tessera-i18n/tests/localization

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Module tree of the `catalogs` test target (declared in `../catalogs.rs` with `#[path = "localization/main.rs"]`): message lookup, formatting and locale negotiation.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Declares `formatting` and `negotiation`. |
| `formatting.rs` | Lookups, plurals and the variables every message names. |
| `negotiation.rs` | The language a `Localizer` is built for and what it reports. |

## For AI Agents

### Working In This Directory
This is not its own test target; run it through `catalogs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-i18n --test catalogs localization`.

### Common Patterns
`FluentArgs` plus `Localizer::with_locale` per shipped locale.

## Dependencies

### Internal
`tessera_i18n::{Localizer, language_name, manifest, shipped_locales}`.

### External
`fluent`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

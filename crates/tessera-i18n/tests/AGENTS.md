# crates/tessera-i18n/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Contract tests of the catalogs and negotiation. `Cargo.toml` sets `autotests = false` and declares exactly three test targets; every other file is a module of one of them.

## Key Files
| File | Description |
|---|---|
| `catalogs.rs` | Test target `catalogs`: `mod`s (by `#[path]`) nearly every top-level `*.rs` file here, plus `localization/main.rs`. |
| `locale_negotiation_contract.rs` | Test target `locale_negotiation_contract`: startup negotiation, `TESSERA_LANG` override, `auto` and English fallback as pure functions. |
| `error_mapping.rs`, `message_ids.rs`, `system_languages.rs`, `shipped_catalogs.rs`, `catalog_discovery.rs`, `orphan_ids.rs` | Error mapping, typed ids, system language chain, embedding fidelity, discovery from the tree, orphan id detection (in `catalogs`). |
| `*_ids.rs`, `*_i18n.rs`, and per-screen files such as `cli_help.rs`, `page_slogan.rs`, `reason_prose.rs` | Per-surface checks that the ids and placeholders a UI reads exist in every locale (in `catalogs`). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `locale_parity/` | Test target `locale_parity` (see `locale_parity/AGENTS.md`) |
| `localization/` | Module of `catalogs`: lookups, plurals, negotiation (see `localization/AGENTS.md`) |
| `common/` | Shared helpers (see `common/AGENTS.md`) |
| `support/` | Shared borrowed-text list (see `support/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- A new top-level test file must be added to `catalogs.rs` as `#[path = "<file>.rs"] mod <file>;`, otherwise it never runs (`autotests = false`).
- Build localizers with `Localizer::with_locale` or explicit `LocaleSources`; never mutate the process environment.

### Testing Requirements
`cargo nextest run --locked -p tessera-i18n --test locale_parity --test catalogs --test locale_negotiation_contract`.

### Common Patterns
Iterate `shipped_locales()` and assert per locale; read ids through `tessera_i18n::manifest`.

## Dependencies

### Internal
`tessera-i18n`.

### External
`fluent`, `fluent-syntax`, `tempfile`, `unicode-normalization`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

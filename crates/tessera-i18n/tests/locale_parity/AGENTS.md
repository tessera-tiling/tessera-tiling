# crates/tessera-i18n/tests/locale_parity

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test target `locale_parity` (`path = "tests/locale_parity/main.rs"`): every shipped catalog exposes the Fluent messages and variables of the English one.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Entry; includes `../common/mod.rs` and `../support/borrowed_text.rs` by `#[path]`. |
| `keys.rs` | Message-id, variable and translation parity between `en` and every catalog. |
| `plurals.rs` | Plural select coverage (Russian needs four categories, CJK none beyond `other`). |
| `glossary.rs` | Glossary terms and retired tiling and pt-BR terms. |
| `retired_terms.rs` | Retired output terms, pt-BR search synonyms, MCP refusal wording. |
| `script.rs` | No catalog corruption; non-Latin catalogs written in their script. |

## For AI Agents

### Working In This Directory
A loanword equal to its English text must be listed in `../support/borrowed_text.rs`, not special-cased in a test.

### Testing Requirements
`cargo nextest run --locked -p tessera-i18n --test locale_parity`.

### Common Patterns
Parse each `tessera.ftl` with `fluent_syntax::parser` and compare id and variable sets against `en`.

## Dependencies

### Internal
`tessera_i18n::{manifest, shipped_locales}`.

### External
`fluent-syntax`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

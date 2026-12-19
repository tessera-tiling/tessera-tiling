# crates/tessera-i18n/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Data shared by parity tests.

## Key Files
| File | Description |
|---|---|
| `borrowed_text.rs` | Ids whose English text a language borrows unchanged (`borrowed_text_keys`), so parity tests allow a loanword to equal its English text. Included by `../locale_parity/main.rs`. |

## For AI Agents

### Working In This Directory
Add an id here only when the locale genuinely uses the English word; untranslated text is a catalog fix, not a list entry.

### Testing Requirements
`cargo nextest run --locked -p tessera-i18n --test locale_parity`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

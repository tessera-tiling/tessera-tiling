# crates/tessera-i18n/i18n

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The embedded Project Fluent catalogs of every shipped locale, plus the agreed translation terms. `build.rs` reads `en/tessera.ftl` as the reference catalog and reruns when this directory changes; `rust-embed` embeds the tree.

## Key Files
| File | Description |
|---|---|
| `GLOSSARY.md` | One term per concept (en to pt-BR table with definitions); new messages reuse these terms. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `en/` | Reference catalog, fallback locale (`en/tessera.ftl`) |
| `pt-BR/`, `es/`, `fr/`, `de/`, `it/`, `ru/`, `zh-CN/`, `ja/`, `ko/` | One `tessera.ftl` per shipped locale |

Each locale folder holds exactly `tessera.ftl` and has no `AGENTS.md`.

## For AI Agents

### Working In This Directory
- Adding a language is a new `<lang>/tessera.ftl` directory; no Rust code changes (shipped locales are derived from the tree).
- Every message id exists in all 10 catalogs with identical placeholders. Ids are lowercase, hyphen-separated, no dots, and start with `error-`, `ui-`, `hud-`, `log-` (log only), `cli-` or `language-`.
- Reuse the terms in `GLOSSARY.md`; retired terms are checked by `locale_parity`.
- Do not add Rust code or other file types here.

### Testing Requirements
`cargo nextest run --locked -p tessera-i18n --test locale_parity`, then `cargo nextest run --locked -p tessera-i18n --test catalogs`.

### Common Patterns
Fluent messages with `{ $var }` placeholders and `select` plurals (Russian needs four plural categories).

## Dependencies

### Internal
Read by `../src/lib.rs` and `../src/manifest.rs`; no other crate embeds these files.

### External
`rust-embed`, `fluent`, `fluent-syntax` (parsed in `../build.rs`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-i18n/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Shared test helpers for the i18n test binaries. Each binary includes `mod.rs` and uses only part of it (`#![allow(dead_code)]`).

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Shared helpers; included with `mod common;` or `#[path = "../common/mod.rs"]` (as `locale_parity/main.rs` does). |

## For AI Agents

### Working In This Directory
Keep helpers surface-neutral; `catalogs.rs` allows `clippy::duplicate_mod` because each suite owns its copy.

### Testing Requirements
Exercised through `cargo nextest run --locked -p tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

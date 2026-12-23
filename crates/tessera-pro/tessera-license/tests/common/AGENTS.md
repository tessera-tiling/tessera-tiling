# crates/tessera-pro/tessera-license/tests/common

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-13

## Purpose
Test signer and shared vectors. Never a production key. Not a test target.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Builds and signs version 2 `tessera.` keys; the three shared vectors signed with `test1` (seed `[7; 32]`) and their generator (`#![allow(dead_code)]`: each test uses a subset). |

## For AI Agents

### Working In This Directory
Include with `mod common;` from a test file.

### Testing Requirements
`cargo nextest run --locked -p tessera-license`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

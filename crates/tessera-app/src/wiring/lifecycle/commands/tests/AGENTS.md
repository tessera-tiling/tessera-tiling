# crates/tessera-app/src/wiring/lifecycle/commands/tests

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-16 · **Updated:** 2026-12-16

## Purpose
Unit-test modules included by `../tests.rs`.

## Key Files
| File | Description |
|---|---|
| `projection.rs` | A repeated projection writes nothing and sends no request. |
| `save.rs` | What a configuration save writes: in place, atomically, over an external edit, and never a projected profile value. |

## For AI Agents

### Working In This Directory
Test-only directory; no production code.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib -E 'test(/wiring::lifecycle::commands::tests/)'`.

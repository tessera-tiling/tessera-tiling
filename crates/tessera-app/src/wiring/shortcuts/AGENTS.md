# crates/tessera-app/src/wiring/shortcuts

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Unit tests for `../shortcuts.rs`, the registration of shortcut bindings with the backend.

## Key Files
| File | Description |
|---|---|
| `tests.rs` | Unit tests included by `shortcuts.rs`. |

## For AI Agents

### Working In This Directory
Test-only directory; no production code.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::shortcuts`; `cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`shortcut_*`).

## Dependencies

### Internal
`super` (shortcuts).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

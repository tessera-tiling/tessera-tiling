# crates/tessera-app/src/wiring/events/reconcile

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Unit tests for `../reconcile.rs`.

## Key Files
| File | Description |
|---|---|
| `tests.rs` | Unit tests included by `reconcile.rs`. |
| `validity.rs` | Reads from the event stream whether the session may still act on its last snapshot. |
| `resize.rs` | Pointer resizes in the event stream: the ratio they leave and the size-limit clamp. |

## For AI Agents

### Working In This Directory
Test-only directory; no production code.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::events::reconcile`.

## Dependencies

### Internal
`super` (reconcile).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

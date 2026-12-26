# crates/tessera-app/src/wiring/events

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Backend event reconciliation: each tick's events and what each asks of the session, plus the pointer drop of a window held for the system's drag tiling.

## Key Files
| File | Description |
|---|---|
| `reconcile.rs` | Draining the backend's event queue. |
| `drop.rs` | A window dropped with the pointer: held, then handled. |
| `tests.rs` | Unit tests (window disappearance, eviction of pending geometry operations, permission log messages). |
| `drop_owed.rs` | Unit tests of what a native-tiler drop owes and sends (private `frames` state); its behaviour is in `tests/commands/events_native_drop.rs`. |
| `reconcile/resize.rs` | Pointer resizes in the event stream: the ratio they leave and the size-limit clamp. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `reconcile/` | Resize handling and unit tests of `reconcile.rs` |

## For AI Agents

### Working In This Directory
- Overflow of the backend event queue is covered by the `event_queue_overflow_and_resnapshot` integration test; keep that path intact when adding event kinds.
- `reconcile/`: Tests: `cargo nextest run --locked -p tessera-app --lib wiring::events::reconcile`.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::events`; `cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`event_queue_overflow_and_resnapshot`).

## Dependencies

### Internal
`tessera_backend`, `tessera_core`, `tessera_i18n`, `tessera_ui`, `super` (the session).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

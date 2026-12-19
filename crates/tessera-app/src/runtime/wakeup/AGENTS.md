# crates/tessera-app/src/runtime/wakeup

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
What the controller loop sleeps on. `machine.rs` holds the pure wake decisions; `../wakeup.rs` owns the runtime handles and timers.

## Key Files
| File | Description |
|---|---|
| `machine.rs` | Pure state machine: `WakeState`, `WakeEvent`, `WakeEffect`, `wake_step`, `next_wake`. No clock, I/O or platform code. |
| `../wakeup.rs` | `follow_backend`, `duplicate_wake_fd`, `waking_sender`, `drive`, `WakeUnavailable`. |

## For AI Agents

### Working In This Directory
- Keep `machine.rs` pure: callers pass instants and events in.
- The descriptor substrate comes from `crate::platform::wake`.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`wake_step`, `wakeup`).

## Dependencies

### Internal
`tessera_core`, `tessera_ui`, `tessera_i18n`, `crate::platform`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

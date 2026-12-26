# crates/tessera-app/src/wiring/observe

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Backend observation: translates snapshots and invalidation events into core `ObservedChange` values, owns the `BackendOutputId -> OutputId` map and the runtime output identity that survives hotplug.

## Key Files
| File | Description |
|---|---|
| `translator.rs` | Snapshot and event translation; the output id map. |
| `outputs.rs` | Runtime output identity assignment and label disambiguation (`OutputIdentitySpaceExhausted`). |
| `windows.rs` | What the inventory lists and what the session keeps of each window. |
| `tests.rs` | Unit tests. |
| `tests/preferences_offer.rs` | The monitor offer and moves the Preferences derive from an observed inventory. |

## For AI Agents

### Working In This Directory
- Backend ids never leak into core state; they are mapped here.
- Observation failures are reported by stage; see `tests/lifecycle/observe_hardening/`.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::observe`; `cargo nextest run --locked -p tessera-app --test lifecycle observe_hardening::`.

## Dependencies

### Internal
`tessera_backend`, `tessera_core`, `tessera_i18n`, `tessera_ui`, `super` (the session).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-app/src/wiring/effects

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Effect execution: the queue the reducer fills is run against the backend facets, and what the backend answers to frame requests is turned into feedback.

## Key Files
| File | Description |
|---|---|
| `execute.rs` | Runs the queued effects against the backend facets. |
| `execute/save_rule.rs` | The floating or workspace rule learned from a window. |
| `conciliation.rs` | The frame plan and the corrections the conciliator asks of the backend. |
| `geometry.rs` | Feedback, settle and the operation trace for a frame request. |
| `tests.rs` | Unit tests. |

## For AI Agents

### Working In This Directory
- A missing capability is reported as unsupported, never as success; a delivered request is not an applied change.
- Policy for retries or backoff belongs to neutral crates, not here.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::effects`; `cargo nextest run --locked -p tessera-app --test layouts tiling_geometry::`.

## Dependencies

### Internal
`tessera_backend`, `tessera_core`, `tessera_i18n`, `tessera_settings`, `tessera_ui`, `super` (the session).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-app/src/wiring/frame_conciliation

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The session's bookkeeping around the conciliator: the frame plan, the latest observation and the answers still unobserved. Most files add an `impl FrameConciliation` block; `trace.rs` and `feedback.rs` do not.

## Key Files
| File | Description |
|---|---|
| `capture.rs` | Takes a fresh inventory read and learns the answers to earlier requests from it. |
| `plan.rs` | Builds the frame plan (`planned_placements`). |
| `reconcile.rs` | Reconciles the conciliator's current orders with the latest observation (`Decision`, give-up handling). |
| `owed.rs` | The relayout the reconciler owes: who arms it and when it is paid. |
| `trace.rs` | Diagnostic events per window (what the conciliator saw, sent and gave up on); enabled with `RUST_LOG=tessera_app=debug`. |
| `feedback.rs` | Debug evidence of suspected feedback loops between Tessera's writes and what it observes; ids only, never a window title. Unit tests in `feedback/tests.rs`. |

## For AI Agents

### Working In This Directory
- `FrameConciliation` is `pub(super)`; it is reached only through `wiring`.
- Trace events are asserted by structured fields in live tests; keep field names stable.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib wiring::frame_conciliation`; `cargo nextest run --locked -p tessera-app --test layouts tiling_geometry::` (`frame_conciliation_and_suppression_invariants`, `conciliation_*`).

## Dependencies

### Internal
`tessera_backend`, `tessera_core`, `tessera_i18n`, `super` (the session).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

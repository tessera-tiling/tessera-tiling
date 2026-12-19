# crates/tessera-core/src/conciliation

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Correcting conciliation: Tessera's orders (frame, iconify, workspace move) are compared with the next observation and retried within a bounded budget until satisfied, explained by an outcome, or reported as a divergence. Time is passed in; nothing here reads a clock.

## Key Files
| File | Description |
|---|---|
| `conciliator.rs` | `LayoutConciliator`: decides each send and retry; `conciliator/tick.rs` is one reconcile pass. |
| `frame_ledger.rs` | `FrameLedger`: the frame order of one window and its late measurement. |
| `ledger.rs` | Order kinds, timing state, shared per-order budget, deadline and give-up. |
| `gate.rs` | Decides which due frame requests go out now; a request waits while the space is still held by another observed window. |
| `order.rs` | `Order`, `StateOrder`, `ObservedWindow`. |
| `report.rs` | `Correction`, `Divergence`, `DivergenceKind`, `GiveUp`, `Reconciliation`, `OrderView`. |
| `settle.rs` | `RetryPolicy`, `SettleOutcome`, `SettleStatus`, `REARM_FLOOR`, `REARM_CEILING`. |
| `verdict.rs` | `Verdict`, `CeilingWitness`, `FloorWitness`, `FloorJudgement`. |

## For AI Agents

### Working In This Directory
- A window without an order is never touched; the retry budget is per order and refills only when a divergence follows a settled period (see the module docs in `../conciliation.rs`).
- Only `conciliation.rs` re-exports; submodules are private.

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_behavior` (module `conciliation`, directory `../../tests/conciliation/`).

## Dependencies

### Internal
`crate::geometry`, `crate::layout`, `crate::model`, `crate::observed`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

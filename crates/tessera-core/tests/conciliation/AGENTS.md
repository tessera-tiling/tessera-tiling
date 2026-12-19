# crates/tessera-core/tests/conciliation

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Conciliator tests: orders, retries, deadlines, late answers and generations, run against a simulated window manager (`support/sim_wm.rs`).

## Key Files
| File | Description |
|---|---|
| `common.rs` | Fixtures shared by the modules. |
| `order_api.rs`, `state_orders.rs`, `frames.rs` | Order API and frame/state orders. |
| `backoff.rs`, `deadlines.rs`, `exhausted_orders.rs`, `generations.rs`, `late_answers.rs`, `slow_client.rs`, `space_hold.rs`, `multi_output.rs` | Retry budget, timing, give-up and space-hold cases. |
| `properties.rs` | Properties of the conciliator against the simulated window manager. |

## For AI Agents

### Testing Requirements
`cargo nextest run --locked -p tessera-core --test core_behavior` (this directory is module `conciliation` of that target, declared in `tests/conciliation.rs`; modules use `#[path]`).

### Working In This Directory
A new test goes into the module of its topic and is declared in `tests/conciliation.rs`. Tests are deterministic and pure: no display, child process, network or temporary files; they assert on `Session`, `Placement`, `Effect` or `CoreError` values.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

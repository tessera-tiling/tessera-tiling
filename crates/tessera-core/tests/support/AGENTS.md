# crates/tessera-core/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test-only fixtures and helpers shared between test modules through `#[path = "support/<file>.rs"]`. Not test targets.

## Key Files
| File | Description |
|---|---|
| `commands.rs` | Fixtures for the command test modules. |
| `geometry.rs` | Layout input fixtures for modules that feed `compute_layout`. |
| `rects.rs` | Literal `Rect` helpers. |
| `windows.rs` | Plain window fixtures. |
| `seams.rs` | Test-only conveniences over the core API. |
| `sim_wm.rs` | Simulated window manager for conciliator property tests: answers frame requests after a latency, clamps, rejects or ignores them. |

## For AI Agents

### Working In This Directory
A module includes only the helpers it needs, with `#[path = "support/<file>.rs"] mod <name>;` in its root file. Keep helpers pure and deterministic.

### Testing Requirements
Exercised by `cargo nextest run --locked -p tessera-core`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

# crates/tessera-app/tests/lifecycle/observe_hardening

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
How the session reports and survives observation failures. Included by `tests/lifecycle/observe_hardening.rs` (target `lifecycle`).

## Key Files
| File | Description |
|---|---|
| `batch.rs, relayout.rs, reporting.rs, summary.rs` | Test modules. |
| `work_area_fallback.rs` | When the backend cannot read a work area, an output with an unchanged coordinate space keeps its last-known area and stays tiled. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test lifecycle observe_hardening::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

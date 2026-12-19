# crates/tessera-app/tests/tiling_geometry

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Tiling geometry through the session: layout math, conciliation, convergence, mouse resize, hotplug and work-area reconcile, minimum-size floor, unmaximize and workspace assignment. Included by `tests/layouts/tiling_geometry.rs` (target `layouts`).

## Key Files
| File | Description |
|---|---|
| `audit_layout_math.rs, areas_move.rs, work_area_pipeline.rs, malformed_layout_report.rs` | Layout math, area moves, work-area pipeline, malformed layouts. |
| `conciliation_*.rs, conc_live_repro.rs, frame_conciliation_and_suppression_invariants.rs, geometry_convergence.rs, geometry_diagnostics.rs, size_limit_convergence.rs, minimum_size_floor.rs` | Conciliation and convergence. |
| `mouse_resize*.rs` | Mouse resize (`mouse_resize_live.rs` is live). |
| `monitor_hotplug_and_work_area_reconcile.rs, topology_changes.rs, unmaximize_policy.rs` | Topology and policy. |
| `workspace_*.rs` | Workspace assignment, metadata relayout and return failure. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test layouts tiling_geometry::`. Live tests print `UNRUN` and return outside their session profile; a skipped test is not a pass. Never run them on the user's display or session bus.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

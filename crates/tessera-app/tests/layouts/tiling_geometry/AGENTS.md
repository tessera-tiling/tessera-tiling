# crates/tessera-app/tests/layouts/tiling_geometry

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Tiling geometry through the session: layout math, conciliation, convergence, mouse resize, hotplug and work-area reconcile, minimum-size floor, unmaximize and workspace assignment. Included by `tests/layouts/tiling_geometry.rs` (target `layouts`).

## Key Files
| File | Description |
|---|---|
| `audit_layout_math.rs, areas_move.rs, work_area_pipeline.rs, malformed_layout_report.rs` | Layout math, area moves, work-area pipeline, malformed layouts. |
| `conciliation_*.rs, frame_conciliation_and_suppression_invariants.rs, geometry_convergence.rs, geometry_diagnostics.rs, size_limit_convergence.rs, minimum_size_floor.rs` | Conciliation and convergence. |
| `mouse_resize*.rs` | Mouse resize. |
| `monitor_hotplug_and_work_area_reconcile.rs, monitor_names.rs, topology_changes.rs, unmaximize_policy.rs` | Topology and policy. |
| `workspace_*.rs` | Workspace assignment, metadata relayout and return failure. |
| `drop_on_monitor.rs` | A window dropped with the pointer belongs to the monitor under the pointer. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `drop_on_monitor/` | Drops between monitors with BSP and with tiling off (see `drop_on_monitor/AGENTS.md`). |
| `size_limit_convergence/` | Window size limits that a monitor cannot hold (see `size_limit_convergence/AGENTS.md`). |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test layouts tiling_geometry::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

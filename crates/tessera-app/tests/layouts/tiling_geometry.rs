// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;

#[path = "tiling_geometry/areas_move.rs"]
mod areas_move;
#[path = "tiling_geometry/arrange_after_drop.rs"]
mod arrange_after_drop;
#[path = "tiling_geometry/audit_layout_math.rs"]
mod audit_layout_math;
#[path = "tiling_geometry/conciliation_floor_audit.rs"]
mod conciliation_floor_audit;
#[path = "tiling_geometry/conciliation_report_audit.rs"]
mod conciliation_report_audit;
#[path = "tiling_geometry/drop_on_monitor.rs"]
mod drop_on_monitor;
#[path = "tiling_geometry/frame_conciliation_and_suppression_invariants.rs"]
mod frame_conciliation_and_suppression_invariants;
#[path = "tiling_geometry/geometry_convergence.rs"]
mod geometry_convergence;
#[path = "tiling_geometry/geometry_diagnostics.rs"]
mod geometry_diagnostics;
#[path = "tiling_geometry/malformed_layout_report.rs"]
mod malformed_layout_report;
#[path = "tiling_geometry/minimum_size_floor.rs"]
mod minimum_size_floor;
#[path = "tiling_geometry/monitor_hotplug_and_work_area_reconcile.rs"]
mod monitor_hotplug_and_work_area_reconcile;
#[path = "tiling_geometry/monitor_names.rs"]
mod monitor_names;
#[path = "tiling_geometry/mouse_resize.rs"]
mod mouse_resize;
#[path = "tiling_geometry/mouse_resize_columns.rs"]
mod mouse_resize_columns;
#[path = "tiling_geometry/profile_layouts.rs"]
mod profile_layouts;
#[path = "tiling_geometry/size_limit_convergence.rs"]
mod size_limit_convergence;
#[path = "tiling_geometry/topology_changes.rs"]
mod topology_changes;
#[path = "tiling_geometry/unmaximize_policy.rs"]
mod unmaximize_policy;
#[path = "tiling_geometry/windows_return.rs"]
mod windows_return;
#[path = "tiling_geometry/windows_return_and_quit.rs"]
mod windows_return_and_quit;
#[path = "tiling_geometry/work_area_pipeline.rs"]
mod work_area_pipeline;
#[path = "tiling_geometry/workspace_assignment.rs"]
mod workspace_assignment;
#[path = "tiling_geometry/workspace_metadata_relayout.rs"]
mod workspace_metadata_relayout;
#[path = "tiling_geometry/workspace_return_failure.rs"]
mod workspace_return_failure;

/// What the EDID says about a monitor of the maker `ABC`; serial 0: it has no serial number.
fn monitor(product: u32, serial: u32) -> Option<tessera_backend::EdidIdentity> {
    tessera_backend::EdidIdentity::from_numbers(0x443, product, serial)
}

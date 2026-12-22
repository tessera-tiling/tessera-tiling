// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[allow(unused_imports)]
use tessera_app_test_support::harness::ui_plugin;

#[cfg(unix)]
#[path = "tiling_geometry/areas_move.rs"]
mod areas_move;
#[cfg(unix)]
#[path = "tiling_geometry/audit_layout_math.rs"]
mod audit_layout_math;
#[cfg(unix)]
#[path = "tiling_geometry/conciliation_floor_audit.rs"]
mod conciliation_floor_audit;
#[cfg(unix)]
#[path = "tiling_geometry/conciliation_report_audit.rs"]
mod conciliation_report_audit;
#[cfg(unix)]
#[path = "tiling_geometry/drop_on_monitor.rs"]
mod drop_on_monitor;
#[cfg(unix)]
#[path = "tiling_geometry/frame_conciliation_and_suppression_invariants.rs"]
mod frame_conciliation_and_suppression_invariants;
#[cfg(unix)]
#[path = "tiling_geometry/geometry_convergence.rs"]
mod geometry_convergence;
#[cfg(unix)]
#[path = "tiling_geometry/geometry_diagnostics.rs"]
mod geometry_diagnostics;
#[cfg(unix)]
#[path = "tiling_geometry/malformed_layout_report.rs"]
mod malformed_layout_report;
#[cfg(unix)]
#[path = "tiling_geometry/minimum_size_floor.rs"]
mod minimum_size_floor;
#[cfg(unix)]
#[path = "tiling_geometry/monitor_hotplug_and_work_area_reconcile.rs"]
mod monitor_hotplug_and_work_area_reconcile;
#[path = "tiling_geometry/mouse_resize.rs"]
mod mouse_resize;
#[path = "tiling_geometry/mouse_resize_columns.rs"]
mod mouse_resize_columns;
#[cfg(unix)]
#[path = "tiling_geometry/size_limit_convergence.rs"]
mod size_limit_convergence;
#[cfg(target_os = "linux")]
#[path = "tiling_geometry/topology_changes.rs"]
mod topology_changes;
#[cfg(target_os = "linux")]
#[path = "tiling_geometry/unmaximize_policy.rs"]
mod unmaximize_policy;
#[cfg(unix)]
#[path = "tiling_geometry/windows_return.rs"]
mod windows_return;
#[cfg(target_os = "linux")]
#[path = "tiling_geometry/work_area_pipeline.rs"]
mod work_area_pipeline;
#[cfg(target_os = "linux")]
#[path = "tiling_geometry/workspace_assignment.rs"]
mod workspace_assignment;
#[cfg(target_os = "linux")]
#[path = "tiling_geometry/workspace_metadata_relayout.rs"]
mod workspace_metadata_relayout;
#[cfg(target_os = "linux")]
#[path = "tiling_geometry/workspace_return_failure.rs"]
mod workspace_return_failure;

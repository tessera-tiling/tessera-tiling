// SPDX-License-Identifier: GPL-3.0-or-later
//! Rectangle geometry, padding and margins, and the invariants every tiling layout must satisfy.
//!
//! One test binary; each submodule under `native_layout/` owns one subject.

#[path = "support/windows.rs"]
mod windows;

#[path = "support/rects.rs"]
mod rects;

#[path = "support/geometry.rs"]
mod layout_fixtures;

#[path = "native_layout/area_conservation.rs"]
mod area_conservation;
#[path = "native_layout/aspect_ratio_non_zero.rs"]
mod aspect_ratio_non_zero;
#[path = "native_layout/audit_layout_math.rs"]
mod audit_layout_math;
#[path = "native_layout/degenerate_work_area.rs"]
mod degenerate_work_area;
#[path = "native_layout/dimension_minimums.rs"]
mod dimension_minimums;
#[path = "native_layout/empty_layout.rs"]
mod empty_layout;
#[path = "native_layout/full_identity.rs"]
mod full_identity;
#[path = "native_layout/geometry.rs"]
mod geometry;
#[path = "native_layout/geometry_fuzz_bounds.rs"]
mod geometry_fuzz_bounds;
#[path = "native_layout/identity_placements.rs"]
mod identity_placements;
#[path = "native_layout/large_window_count.rs"]
mod large_window_count;
#[path = "native_layout/layout_count_scaling.rs"]
mod layout_count_scaling;
#[path = "native_layout/layout_placements_count.rs"]
mod layout_placements_count;
#[path = "native_layout/layout_split_boundary_exactness.rs"]
mod layout_split_boundary_exactness;
#[path = "native_layout/layout_stack_evenness.rs"]
mod layout_stack_evenness;
#[path = "native_layout/min_max_bounds.rs"]
mod min_max_bounds;
#[path = "native_layout/native_equal_margin_symmetry.rs"]
mod native_equal_margin_symmetry;
#[path = "native_layout/native_equal_padding_symmetry.rs"]
mod native_equal_padding_symmetry;
#[path = "native_layout/native_placement_aspect_bound_check.rs"]
mod native_placement_aspect_bound_check;
#[path = "native_layout/native_placements_ordering_stability.rs"]
mod native_placements_ordering_stability;
#[path = "native_layout/native_rounding_consistency.rs"]
mod native_rounding_consistency;
#[path = "native_layout/native_three_column_partial_occupancy.rs"]
mod native_three_column_partial_occupancy;
#[path = "native_layout/non_negative_coords.rs"]
mod non_negative_coords;
#[path = "native_layout/order_inversion_parity.rs"]
mod order_inversion_parity;
#[path = "native_layout/overflow_safety.rs"]
mod overflow_safety;
#[path = "native_layout/padding_margins.rs"]
mod padding_margins;
#[path = "native_layout/padding_underflow.rs"]
mod padding_underflow;
#[path = "native_layout/pixel_consolidation.rs"]
mod pixel_consolidation;
#[path = "native_layout/placement_bounds.rs"]
mod placement_bounds;
#[path = "native_layout/placement_determinism.rs"]
mod placement_determinism;
#[path = "native_layout/placement_exhaustiveness.rs"]
mod placement_exhaustiveness;
#[path = "native_layout/placement_ids.rs"]
mod placement_ids;
#[path = "native_layout/placement_non_empty_dimensions.rs"]
mod placement_non_empty_dimensions;
#[path = "native_layout/placement_non_empty_slots.rs"]
mod placement_non_empty_slots;
#[path = "native_layout/placement_non_overlap.rs"]
mod placement_non_overlap;
#[path = "native_layout/placements_immutability.rs"]
mod placements_immutability;
#[path = "native_layout/ratio_determinism.rs"]
mod ratio_determinism;
#[path = "native_layout/rect_clamping_math.rs"]
mod rect_clamping_math;
#[path = "native_layout/rect_half_open.rs"]
mod rect_half_open;
#[path = "native_layout/rect_half_open_disjoint.rs"]
mod rect_half_open_disjoint;
#[path = "native_layout/rect_intersection_math.rs"]
mod rect_intersection_math;
#[path = "native_layout/rect_invariants.rs"]
mod rect_invariants;
#[path = "native_layout/rect_ops.rs"]
mod rect_ops;
#[path = "native_layout/rect_overlap_symmetry.rs"]
mod rect_overlap_symmetry;
#[path = "native_layout/single_window_full_area.rs"]
mod single_window_full_area;
#[path = "native_layout/single_window_layout.rs"]
mod single_window_layout;
#[path = "native_layout/split_ratio_extremes.rs"]
mod split_ratio_extremes;
#[path = "native_layout/translate_frame.rs"]
mod translate_frame;
#[path = "native_layout/work_area_offsets.rs"]
mod work_area_offsets;
#[path = "native_layout/zero_margin_padding.rs"]
mod zero_margin_padding;
#[path = "native_layout/zero_margin_placements.rs"]
mod zero_margin_placements;
#[path = "native_layout/zero_padding_bounds.rs"]
mod zero_padding_bounds;

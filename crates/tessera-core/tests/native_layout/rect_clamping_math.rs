// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Rect, translate_frame};

use crate::native_layout::rects::rect;

fn clamp_rect(frame: Rect, boundary: Rect) -> Rect {
    translate_frame(frame, &[boundary], boundary)
}

#[test]
fn clamping_rectangle_partially_outside_boundary_clamps_coordinates_to_boundary_origin() {
    let boundary = rect(100, 200, 400, 300);

    // Partially outside left boundary: x < boundary.x()
    let left_overflow = rect(70, 250, 150, 100);
    let clamped_left = clamp_rect(left_overflow, boundary);
    assert_eq!(clamped_left.x(), boundary.x());
    assert_eq!(clamped_left.y(), 250);
    assert_eq!(clamped_left.width(), 150);
    assert_eq!(clamped_left.height(), 100);

    // Partially outside top boundary: y < boundary.y()
    let top_overflow = rect(150, 180, 150, 100);
    let clamped_top = clamp_rect(top_overflow, boundary);
    assert_eq!(clamped_top.x(), 150);
    assert_eq!(clamped_top.y(), boundary.y());
    assert_eq!(clamped_top.width(), 150);
    assert_eq!(clamped_top.height(), 100);

    // Partially outside both left and top boundaries
    let corner_overflow = rect(50, 150, 120, 120);
    let clamped_corner = clamp_rect(corner_overflow, boundary);
    assert_eq!(clamped_corner.x(), boundary.x());
    assert_eq!(clamped_corner.y(), boundary.y());
}

#[test]
fn clamping_rectangle_extending_past_right_or_bottom_boundary_clamps_dimensions_or_offset() {
    let boundary = rect(0, 0, 500, 400);

    // Extending past right boundary with size fitting boundary: clamps offset x
    let right_overflow = rect(450, 50, 100, 80);
    let clamped_right = clamp_rect(right_overflow, boundary);
    assert_eq!(clamped_right.x(), 400);
    assert_eq!(clamped_right.y(), 50);
    assert_eq!(clamped_right.width(), 100);
    assert_eq!(clamped_right.height(), 80);
    assert_eq!(
        clamped_right.x() + clamped_right.width() as i32,
        boundary.x() + boundary.width() as i32
    );

    // Extending past bottom boundary with size fitting boundary: clamps offset y
    let bottom_overflow = rect(50, 350, 100, 100);
    let clamped_bottom = clamp_rect(bottom_overflow, boundary);
    assert_eq!(clamped_bottom.x(), 50);
    assert_eq!(clamped_bottom.y(), 300);
    assert_eq!(clamped_bottom.width(), 100);
    assert_eq!(clamped_bottom.height(), 100);
    assert_eq!(
        clamped_bottom.y() + clamped_bottom.height() as i32,
        boundary.y() + boundary.height() as i32
    );

    // Extending past both boundaries with dimensions exceeding boundary: clamps dimensions to boundary extents
    let oversized = rect(50, 50, 800, 600);
    let clamped_oversized = clamp_rect(oversized, boundary);
    assert_eq!(clamped_oversized.x(), boundary.x());
    assert_eq!(clamped_oversized.y(), boundary.y());
    assert_eq!(clamped_oversized.width(), boundary.width());
    assert_eq!(clamped_oversized.height(), boundary.height());
}

#[test]
fn rectangle_already_inside_boundary_remains_unchanged_under_clamping() {
    let boundary = rect(50, 100, 800, 600);

    // Strictly interior rectangle
    let interior = rect(120, 180, 200, 150);
    assert_eq!(clamp_rect(interior, boundary), interior);

    // Rectangle flush with top-left origin
    let flush_origin = rect(50, 100, 100, 100);
    assert_eq!(clamp_rect(flush_origin, boundary), flush_origin);

    // Rectangle flush with bottom-right corner
    let flush_corner = rect(650, 500, 200, 200);
    assert_eq!(clamp_rect(flush_corner, boundary), flush_corner);

    // Rectangle exactly identical to boundary
    assert_eq!(clamp_rect(boundary, boundary), boundary);
}

#[test]
fn clamping_maintains_positive_width_and_height() {
    let boundary = rect(0, 0, 100, 100);

    // Minimal 1x1 rectangle
    let tiny = rect(-50, -50, 1, 1);
    let clamped_tiny = clamp_rect(tiny, boundary);
    assert_eq!(clamped_tiny, rect(0, 0, 1, 1));

    // Large rectangle exceeding boundary
    let huge = rect(200, 200, u32::MAX, u32::MAX);
    let clamped_huge = clamp_rect(huge, boundary);
    assert_eq!(clamped_huge.width(), boundary.width());
    assert_eq!(clamped_huge.height(), boundary.height());

    // Disjoint rectangle far outside boundary
    let disjoint = rect(-1000, -1000, 50, 50);
    let clamped_disjoint = clamp_rect(disjoint, boundary);
    assert_eq!(clamped_disjoint, rect(0, 0, 50, 50));
}

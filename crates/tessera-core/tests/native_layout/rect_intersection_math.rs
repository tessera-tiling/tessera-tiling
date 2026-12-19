// SPDX-License-Identifier: GPL-3.0-or-later
use crate::native_layout::rects::rect;

#[test]
fn intersection_returns_exact_shared_bounds_for_overlapping_rectangles() {
    assert_eq!(
        rect(10, 20, 30, 40).intersection(rect(25, 35, 30, 40)),
        Some(rect(25, 35, 15, 25))
    );
}

#[test]
fn intersection_returns_none_for_rectangles_touching_at_boundary() {
    assert_eq!(rect(0, 0, 10, 10).intersection(rect(10, 0, 10, 10)), None);
}

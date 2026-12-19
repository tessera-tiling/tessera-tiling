// SPDX-License-Identifier: GPL-3.0-or-later
use crate::native_layout::rects::rect;

#[test]
fn coordinates_are_origin_plus_extent_without_off_by_one() {
    let rectangle = rect(-17, 23, 41, 13);

    assert_eq!(i64::from(rectangle.x()) + i64::from(rectangle.width()), 24);
    assert_eq!(i64::from(rectangle.y()) + i64::from(rectangle.height()), 36);
}

#[test]
fn extent_can_reach_past_i32_max_without_signed_overflow() {
    let rectangle = rect(i32::MAX, i32::MAX, 1, 1);

    assert_eq!(
        i64::from(rectangle.x()) + i64::from(rectangle.width()),
        i64::from(i32::MAX) + 1
    );
    assert_eq!(
        i64::from(rectangle.y()) + i64::from(rectangle.height()),
        i64::from(i32::MAX) + 1
    );
}

#[test]
fn intersection_uses_half_open_edges_for_containment() {
    let rectangle = rect(10, 20, 30, 40);

    assert_eq!(
        rectangle.intersection(rect(11, 21, 1, 1)),
        Some(rect(11, 21, 1, 1))
    );
    assert_eq!(
        rectangle.intersection(rect(10, 20, 1, 1)),
        Some(rect(10, 20, 1, 1))
    );
    assert_eq!(rectangle.intersection(rect(40, 20, 1, 1)), None);
    assert_eq!(rectangle.intersection(rect(10, 60, 1, 1)), None);
    assert_eq!(rectangle.intersection(rect(9, 20, 1, 1)), None);
    assert_eq!(rectangle.intersection(rect(10, 19, 1, 1)), None);
}

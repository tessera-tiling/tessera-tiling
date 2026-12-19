// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, translate_frame};

use crate::native_layout::rects::rect;

#[test]
fn inset_moves_origin_and_shrinks_each_edge_by_its_margin() {
    let original = rect(10, 20, 100, 80);
    let inset = original
        .inset(Insets {
            top: 3,
            right: 7,
            bottom: 11,
            left: 5,
        })
        .expect("valid margins should produce non-empty rectangle");

    assert_eq!(inset, rect(15, 23, 88, 66));
}

#[test]
fn inset_rejects_margins_larger_than_dimensions_without_overflow() {
    let original = rect(0, 0, 10, 8);

    assert_eq!(
        original.inset(Insets {
            left: 11,
            ..Insets::default()
        }),
        None
    );
    assert_eq!(
        original.inset(Insets {
            left: 6,
            right: 5,
            ..Insets::default()
        }),
        None
    );
    assert_eq!(
        original.inset(Insets {
            top: u32::MAX,
            ..Insets::default()
        }),
        None
    );
}

#[test]
fn inset_rejects_unrepresentable_origin_without_integer_overflow() {
    let original = rect(i32::MAX, i32::MIN, 10, 10);

    assert_eq!(
        original.inset(Insets {
            left: 1,
            ..Insets::default()
        }),
        None
    );
}

#[test]
fn translate_frame_preserves_size_and_applies_source_relative_origin() {
    let frame = rect(20, 30, 40, 50);
    let source = rect(0, 0, 100, 100);
    let target = rect(200, 300, 300, 300);

    assert_eq!(
        translate_frame(frame, &[source], target),
        rect(220, 330, 40, 50)
    );
}

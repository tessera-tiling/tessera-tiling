// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::translate_frame;

use crate::native_layout::rects::rect;

#[test]
fn translation_preserves_exact_dimensions() {
    let frame = rect(20, 30, 40, 50);
    let source = rect(0, 0, 100, 100);
    let target = rect(200, 300, 300, 300);

    let translated = translate_frame(frame, &[source], target);

    assert_eq!((translated.width(), translated.height()), (40, 50));
}

#[test]
fn positive_offsets_translate_both_coordinates() {
    let frame = rect(30, 40, 20, 25);
    let source = rect(10, 20, 100, 100);
    let target = rect(200, 300, 200, 200);

    assert_eq!(
        translate_frame(frame, &[source], target),
        rect(220, 320, 20, 25)
    );
}

#[test]
fn negative_offsets_translate_both_coordinates() {
    let frame = rect(50, 80, 20, 25);
    let source = rect(60, 100, 100, 100);
    let target = rect(100, 200, 200, 200);

    assert_eq!(
        translate_frame(frame, &[source], target),
        rect(100, 200, 20, 25)
    );
}

#[test]
fn crossing_origin_preserves_dimensions_and_relative_offset() {
    let frame = rect(-10, -20, 30, 40);
    let source = rect(-30, -40, 100, 100);
    let target = rect(0, 0, 200, 200);

    assert_eq!(
        translate_frame(frame, &[source], target),
        rect(20, 20, 30, 40)
    );
}

#[test]
fn zero_offset_returns_identical_geometry() {
    let frame = rect(20, 30, 40, 50);
    let source = rect(0, 0, 100, 100);

    assert_eq!(translate_frame(frame, &[source], source), frame);
}

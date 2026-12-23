// SPDX-License-Identifier: GPL-3.0-or-later
use crate::geometry::seams::*;

use tessera_core::geometry::{CoordinateSpace, RationalScale, Rect, Rotation, quantize_rational};

#[test]
fn a_scale_of_one_and_a_half_keeps_the_geometry_inside_the_output() {
    let output_bounds = Rect::new(0, 0, 1920, 1080).expect("valid output bounds");
    let scale = RationalScale::new(3, 2).expect("valid 1.5 scale");
    let space =
        CoordinateSpace::from_output_with_rotation(output_bounds, scale, Some(Rotation::Normal));

    let global_rect = space
        .to_global_rect(output_bounds)
        .expect("valid logical bounds");
    assert_eq!(
        global_rect,
        Rect::new(0, 0, 1280, 720).expect("1280x720 logical bounds")
    );

    let full_native = space
        .to_local_rect(global_rect)
        .expect("to_local_rect for full bounds");
    assert_eq!(full_native, output_bounds);
    assert!(output_bounds.contains_rect(full_native));

    let left_col = Rect::new(0, 0, 640, 720).expect("valid left column");
    let right_col = Rect::new(640, 0, 640, 720).expect("valid right column");

    let left_native = space
        .to_local_rect(left_col)
        .expect("to_local_rect for left column");
    let right_native = space
        .to_local_rect(right_col)
        .expect("to_local_rect for right column");

    assert!(output_bounds.contains_rect(left_native));
    assert!(output_bounds.contains_rect(right_native));

    assert_eq!(
        left_native.x() + left_native.width() as i32,
        right_native.x(),
        "shared edge must meet with no gap and no overlap"
    );
    assert_eq!(
        left_native.width() + right_native.width(),
        1920,
        "sum of column widths must exactly equal output physical width"
    );

    let col1 = Rect::new(0, 0, 426, 720).expect("valid col 1");
    let col2 = Rect::new(426, 0, 428, 720).expect("valid col 2");
    let col3 = Rect::new(854, 0, 426, 720).expect("valid col 3");

    let nc1 = space.to_local_rect(col1).expect("col 1 native");
    let nc2 = space.to_local_rect(col2).expect("col 2 native");
    let nc3 = space.to_local_rect(col3).expect("col 3 native");

    assert!(output_bounds.contains_rect(nc1));
    assert!(output_bounds.contains_rect(nc2));
    assert!(output_bounds.contains_rect(nc3));

    assert_eq!(nc1.x() + nc1.width() as i32, nc2.x());
    assert_eq!(nc2.x() + nc2.width() as i32, nc3.x());
    assert_eq!(nc1.width() + nc2.width() + nc3.width(), 1920);

    let test_sub_rects = [
        Rect::new(0, 0, 100, 100).unwrap(),
        Rect::new(1180, 0, 100, 100).unwrap(),
        Rect::new(0, 620, 100, 100).unwrap(),
        Rect::new(1180, 620, 100, 100).unwrap(),
        Rect::new(1279, 719, 1, 1).unwrap(),
        Rect::new(0, 0, 1, 720).unwrap(),
        Rect::new(0, 0, 1280, 1).unwrap(),
        Rect::new(300, 200, 500, 300).unwrap(),
    ];

    for sub in test_sub_rects {
        let native = space
            .to_local_rect(sub)
            .expect("sub-rect to native succeeds");
        assert!(
            output_bounds.contains_rect(native),
            "sub-rect {sub:?} scaled to {native:?} must remain inside output bounds {output_bounds:?}"
        );
    }
}

#[test]
fn scale_and_origin_conversions_are_reversible() {
    let scale = RationalScale::new(3, 2).expect("valid scale");

    let positive_space = CoordinateSpace::from_output_with_rotation(
        Rect::new(1920, 0, 1920, 1080).expect("valid output bounds"),
        scale,
        Some(Rotation::Normal),
    );

    let logical_grid_rect = Rect::new(1920, 0, 640, 720).expect("aligned rect");
    let local = positive_space
        .to_local_rect(logical_grid_rect)
        .expect("to_local_rect");
    let restored = positive_space
        .to_global_rect(local)
        .expect("to_global_rect");
    assert_eq!(restored, logical_grid_rect);

    let negative_space = CoordinateSpace::from_output_with_rotation(
        Rect::new(-1920, 0, 1920, 1080).expect("valid output bounds"),
        scale,
        Some(Rotation::Normal),
    );

    let neg_logical_rect = Rect::new(-1920, 0, 640, 720).expect("neg aligned rect");
    let neg_local = negative_space
        .to_local_rect(neg_logical_rect)
        .expect("to_local_rect negative origin");
    let neg_restored = negative_space
        .to_global_rect(neg_local)
        .expect("to_global_rect negative origin");
    assert_eq!(neg_restored, neg_logical_rect);
}

#[test]
fn negative_origin_translation_keeps_tiles_contiguous_and_bounded_drift() {
    // 144/96 is 3/2 (Windows 150%). 2/3 is its inverse, a scale below one, where
    // logical -> native -> logical is not idempotent.
    for (num, den) in [(3, 2), (2, 3)] {
        let scale = RationalScale::new(num, den).expect("valid scale");
        // The output sits at x = -1920 in the global space; `output` is its
        // native (output-local) rectangle.
        let placed = Rect::new(-1920, 0, 1920, 1080).expect("valid output bounds");
        let space =
            CoordinateSpace::from_output_with_rotation(placed, scale, Some(Rotation::Normal));
        let output = Rect::new(0, 0, 1920, 1080).expect("valid native bounds");

        let logical = space.to_global_rect(output).expect("logical bounds");
        assert_eq!(
            space.to_local_rect(logical).expect("full bounds native"),
            output,
            "full logical bounds must map to the whole output for {num}/{den}"
        );

        // Three adjacent logical columns that lie inside the output after the
        // origin is subtracted: the native tiles must be contiguous, with no
        // gap and no overlap. The origin translation is what is exercised here,
        // not sign-dependent rounding below zero.
        let w = logical.width() as i32;
        let cuts = [0, w / 3, 2 * w / 3, w];
        let mut edge = 0;
        for pair in cuts.windows(2) {
            let col = Rect::new(
                logical.x() + pair[0],
                0,
                (pair[1] - pair[0]) as u32,
                logical.height(),
            )
            .expect("valid column");
            let native = space.to_local_rect(col).expect("column native");
            assert_eq!(native.x(), edge, "gap or overlap for {num}/{den}");
            edge = native.x() + native.width() as i32;
        }
        assert_eq!(edge, 1920, "tiles must cover the output for {num}/{den}");

        // Logical -> native -> logical left-edge drift across the whole span.
        let mut worst = 0;
        for x in logical.x()..logical.x() + w - 3 {
            let local = space
                .to_local_rect(Rect::new(x, 0, 3, 1).expect("valid probe"))
                .expect("probe native");
            let back = space.to_global_rect(local).expect("probe logical").x();
            worst = worst.max((back - x).abs());
        }
        assert!(worst <= 1, "drift of {worst} px for {num}/{den}");
    }
}

#[test]
fn conversions_have_no_repeated_rounding_drift() {
    let scale = RationalScale::new(3, 2).expect("valid scale");
    let output = Rect::new(0, 0, 1920, 1080).expect("valid output bounds");
    let space = CoordinateSpace::from_output_with_rotation(output, scale, Some(Rotation::Normal));

    let logical_target = Rect::new(10, 20, 500, 300).expect("valid rect");

    let first_native = space
        .to_local_rect(logical_target)
        .expect("initial to_local_rect");
    for _ in 0..100 {
        let repeated = space
            .to_local_rect(logical_target)
            .expect("repeated to_local_rect");
        assert_eq!(
            repeated, first_native,
            "repeated quantization of the same logical target must produce identical native edges"
        );
    }

    let mut current_local = first_native;
    for _ in 0..100 {
        let global = space.to_global_rect(current_local).expect("to_global_rect");
        let next_local = space.to_local_rect(global).expect("to_local_rect");
        assert_eq!(
            current_local, next_local,
            "roundtrip between local and global must be idempotent with zero drift"
        );
        current_local = next_local;
    }
}

#[test]
fn edge_quantization_away_from_zero_matches_spec_examples() {
    // The spec's example: the edges 0, 50 and 100 at a scale of 3/2 become 0,
    // 75 and 150, and the negative interval -1 at that scale becomes -2.
    assert_eq!(quantize_rational(0, 2), Ok(0));
    assert_eq!(quantize_rational(50 * 3, 2), Ok(75));
    assert_eq!(quantize_rational(100 * 3, 2), Ok(150));
    assert_eq!(quantize_rational(-3, 2), Ok(-2));
}

#[test]
fn edge_quantization_error_is_at_most_half_a_pixel_over_negative_and_positive_ranges() {
    // 144/96 is 3/2 (Windows 150%). The bound is checked in exact integers:
    // |round(x*p/q) - x*p/q| <= 1/2 is 2*|round*q - x*p| <= q.
    for (p, q) in [(5_i64, 4_i64), (3, 2), (144, 96)] {
        for x in -1000..=1000_i64 {
            let rounded = quantize_rational(x * p, q).expect("quantize");
            let error_times_2q = 2 * (rounded * q - x * p).abs();
            assert!(
                error_times_2q <= q,
                "x={x} at {p}/{q} rounded to {rounded}, more than half a pixel away"
            );
        }
    }
}

#[test]
fn rotation_transforms_dimensions_and_is_reversible() {
    assert_eq!(
        Rotation::Normal.transform_dimensions(1920, 1080),
        (1920, 1080)
    );
    assert_eq!(
        Rotation::Rotate90.transform_dimensions(1920, 1080),
        (1080, 1920)
    );
    assert_eq!(
        Rotation::Rotate180.transform_dimensions(1920, 1080),
        (1920, 1080)
    );
    assert_eq!(
        Rotation::Rotate270.transform_dimensions(1920, 1080),
        (1080, 1920)
    );

    let rect = Rect::new(10, 20, 100, 200).expect("valid rect");
    let scale = RationalScale::ONE;

    for rot in [
        Rotation::Normal,
        Rotation::Rotate90,
        Rotation::Rotate180,
        Rotation::Rotate270,
    ] {
        let output = Rect::new(0, 0, 1920, 1080).expect("valid output bounds");
        let space = CoordinateSpace::from_output_with_rotation(output, scale, Some(rot));
        let local = space.to_local_rect(rect).expect("to_local_rect");
        let restored = space.to_global_rect(local).expect("to_global_rect");
        assert_eq!(restored, rect, "rotation {rot:?} must be reversible");
    }
}

#[test]
fn rational_scale_invariants_and_error_handling() {
    assert_eq!(RationalScale::new(0, 1), None);
    assert_eq!(RationalScale::new(1, 0), None);
    assert_eq!(RationalScale::new(0, 0), None);

    let s1 = RationalScale::new(300, 200).expect("valid scale");
    let s2 = RationalScale::new(3, 2).expect("valid scale");
    assert_eq!(s1, s2);
    assert_eq!(s1.numerator(), 3);
    assert_eq!(s1.denominator(), 2);
    assert_eq!(s1.invert().invert(), s1);

    let ident = RationalScale::ONE;
    assert_eq!(ident.invert(), ident);

    let inv = s1.invert();
    assert_eq!(inv.numerator(), 2);
    assert_eq!(inv.denominator(), 3);
}

#[test]
fn bounding_box_covers_all_rects_and_rejects_overflow() {
    let a = Rect::new(-10, 5, 20, 10).expect("rect");
    let b = Rect::new(30, -4, 5, 6).expect("rect");
    assert_eq!(Rect::bounding_box([a, b]), Rect::new(-10, -4, 45, 19));
    assert_eq!(Rect::bounding_box([a]), Some(a));
    assert_eq!(Rect::bounding_box([]), None);

    let low = Rect::new(i32::MIN, 0, 1, 1).expect("rect");
    let high = Rect::new(i32::MAX, 0, 1, 1).expect("rect");
    assert_eq!(Rect::bounding_box([low, high]), None);
}

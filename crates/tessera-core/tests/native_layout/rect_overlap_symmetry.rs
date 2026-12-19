// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;

use crate::native_layout::rects::rect;

fn translate(r: Rect, dx: i32, dy: i32) -> Rect {
    Rect::new(r.x() + dx, r.y() + dy, r.width(), r.height())
        .expect("translated test rectangle must remain valid")
}

#[test]
fn self_intersection_always_returns_some_self() {
    let rectangles = [
        rect(0, 0, 1, 1),
        rect(10, 20, 100, 200),
        rect(-50, -100, 300, 400),
        rect(-1000, 500, 50, 80),
        rect(i32::MIN / 2, i32::MAX / 2, 640, 480),
    ];

    for r in rectangles {
        assert_eq!(
            r.intersection(r),
            Some(r),
            "self-intersection for {r:?} must return Some(self)"
        );
    }
}

#[test]
fn intersection_symmetry_holds_under_arbitrary_coordinate_translation() {
    let test_pairs = [
        // Overlapping
        (rect(10, 20, 50, 60), rect(30, 40, 50, 60)),
        // Contained
        (rect(0, 0, 150, 150), rect(30, 30, 40, 40)),
        // Adjacent
        (rect(0, 0, 40, 40), rect(40, 0, 40, 40)),
        // Disjoint
        (rect(0, 0, 30, 30), rect(100, 100, 30, 30)),
    ];

    let translations = [
        (0, 0),
        (50, 75),
        (-100, -200),
        (1000, -500),
        (-250, 400),
        (10_000, 20_000),
    ];

    for (a, b) in test_pairs {
        for (dx, dy) in translations {
            let a_trans = translate(a, dx, dy);
            let b_trans = translate(b, dx, dy);

            assert_eq!(
                a_trans.intersection(b_trans),
                b_trans.intersection(a_trans),
                "symmetry must hold for translated rects by ({dx}, {dy})"
            );

            // Invariance check: intersection of translated rects equals translated intersection
            let expected_trans = a.intersection(b).map(|inter| translate(inter, dx, dy));
            assert_eq!(
                a_trans.intersection(b_trans),
                expected_trans,
                "translated intersection must match intersection of translated rects"
            );
        }
    }
}

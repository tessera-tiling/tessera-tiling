// SPDX-License-Identifier: GPL-3.0-or-later
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};
use tessera_core::geometry::{Insets, Point, Rect};

/// Fixed per-property seeds keep CI reproducible; persistence is off so no
/// regression files are written into the repository.
fn config(seed: u64) -> ProptestConfig {
    ProptestConfig {
        cases: 1000,
        failure_persistence: None,
        rng_seed: RngSeed::Fixed(seed),
        ..ProptestConfig::default()
    }
}

fn rect_strategy() -> impl Strategy<Value = Rect> {
    (
        -10_000i32..=10_000,
        -10_000i32..=10_000,
        1u32..=10_000,
        1u32..=10_000,
    )
        .prop_map(|(x, y, w, h)| Rect::new(x, y, w, h).expect("valid rect bounds"))
}

proptest! {
    #![proptest_config(config(0xCAFE_BABE_0001))]
    #[test]
    fn intersection_symmetry(a in rect_strategy(), b in rect_strategy()) {
        prop_assert_eq!(
            a.intersection(b),
            b.intersection(a),
            "intersection must be symmetric for a={:?} b={:?}",
            a,
            b
        );
    }
}

proptest! {
    #![proptest_config(config(0xCAFE_BABE_0002))]
    #[test]
    fn intersection_matches_exact_oracle(a in rect_strategy(), b in rect_strategy()) {
        let oracle = {
            let l = i64::from(a.x()).max(i64::from(b.x()));
            let r = (i64::from(a.x()) + i64::from(a.width()))
                .min(i64::from(b.x()) + i64::from(b.width()));
            let t = i64::from(a.y()).max(i64::from(b.y()));
            let btm = (i64::from(a.y()) + i64::from(a.height()))
                .min(i64::from(b.y()) + i64::from(b.height()));
            if l < r && t < btm {
                Some(
                    Rect::new(
                        i32::try_from(l).unwrap(),
                        i32::try_from(t).unwrap(),
                        u32::try_from(r - l).unwrap(),
                        u32::try_from(btm - t).unwrap(),
                    )
                    .unwrap(),
                )
            } else {
                None
            }
        };
        prop_assert_eq!(a.intersection(b), oracle);
    }
}

proptest! {
    #![proptest_config(config(0xCAFE_BABE_0003))]
    #[test]
    fn point_in_intersection_iff_in_both_operands(
        a in rect_strategy(),
        b in rect_strategy(),
        px in -10_000i32..=20_000,
        py in -10_000i32..=20_000,
    ) {
        let point = Point::new(px, py);
        let in_intersection = a.intersection(b).is_some_and(|i| i.contains_point(point));
        prop_assert_eq!(in_intersection, a.contains_point(point) && b.contains_point(point));
    }
}

proptest! {
    #![proptest_config(config(0xCAFE_BABE_0004))]
    #[test]
    fn inset_on_randomized_rectangles_with_valid_margins_never_inverts_coordinates(
        rect in rect_strategy(),
        lr in (0u32..=10_000, 0u32..=10_000),
        tb in (0u32..=10_000, 0u32..=10_000),
    ) {
        // Each side is capped at half the free span, so left+right and top+bottom
        // always fit inside the rectangle.
        let max_lr = rect.width().saturating_sub(1) / 2;
        let max_tb = rect.height().saturating_sub(1) / 2;
        let insets = Insets {
            top: tb.0 % (max_tb + 1),
            right: lr.1 % (max_lr + 1),
            bottom: tb.1 % (max_tb + 1),
            left: lr.0 % (max_lr + 1),
        };

        let inner = rect.inset(insets);
        prop_assert!(
            inner.is_some(),
            "valid insets {:?} must produce Some(Rect) for {:?}",
            insets,
            rect
        );
        let inner = inner.expect("insets are valid");

        let expected = Rect::new(
            rect.x() + insets.left as i32,
            rect.y() + insets.top as i32,
            rect.width() - insets.left - insets.right,
            rect.height() - insets.top - insets.bottom,
        )
        .unwrap();
        prop_assert_eq!(inner, expected);
    }
}

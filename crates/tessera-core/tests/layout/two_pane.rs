// SPDX-License-Identifier: GPL-3.0-or-later
//! Two-pane layout.

mod native_twopane_layout {
    use tessera_core::geometry::{Insets, Rect};
    use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

    use crate::layout::geometry::tiles;
    use crate::layout::rects::rect;

    fn options(main_pane_count: usize, main_pane_ratio: f64) -> LayoutOptions {
        LayoutOptions {
            main_pane_count,
            main_pane_ratio,
            margins: Insets::default(),
        }
    }

    fn frames(actual: &[tessera_core::layout::Placement]) -> Vec<Rect> {
        actual.iter().map(|placement| placement.frame).collect()
    }

    #[test]
    fn equal_split_places_dual_master_panes_on_left_and_secondary_on_right() {
        let area = rect(13, -7, 1000, 800);
        let actual = compute_layout(LayoutId::TwoPane, area, &tiles(3), &options(2, 0.5)).unwrap();

        assert_eq!(
            frames(&actual),
            [
                rect(13, -7, 500, 800),
                rect(13, -7, 500, 800),
                rect(513, -7, 500, 800),
            ]
        );
    }

    #[test]
    fn secondary_windows_share_the_secondary_master_frame() {
        let area = rect(-1920, 30, 1200, 800);
        let actual = compute_layout(LayoutId::TwoPane, area, &tiles(5), &options(1, 0.6)).unwrap();

        assert_eq!(
            frames(&actual),
            [
                rect(-1920, 30, 720, 800),
                rect(-1200, 30, 480, 800),
                rect(-1200, 30, 480, 800),
                rect(-1200, 30, 480, 800),
                rect(-1200, 30, 480, 800),
            ]
        );
    }

    #[test]
    fn split_ratio_scales_primary_and_secondary_columns_proportionally() {
        let area = rect(100, 20, 1000, 700);

        for (ratio, primary_width, secondary_width) in
            [(0.25, 250, 750), (0.6, 600, 400), (0.8, 800, 200)]
        {
            let actual =
                compute_layout(LayoutId::TwoPane, area, &tiles(2), &options(1, ratio)).unwrap();
            assert_eq!(
                frames(&actual),
                [
                    rect(100, 20, primary_width, 700),
                    rect(100 + primary_width as i32, 20, secondary_width, 700),
                ],
                "ratio {ratio}"
            );
        }
    }

    #[test]
    fn single_window_uses_full_work_area_without_applying_split_ratio() {
        let area = rect(-40, 17, 1001, 701);

        for layout in [LayoutId::TwoPane, LayoutId::TwoPaneRight] {
            let actual = compute_layout(layout, area, &tiles(1), &options(2, 0.25)).unwrap();
            assert_eq!(frames(&actual), [area], "{layout:?}");
        }
    }

    #[test]
    fn odd_width_split_covers_area_exactly_with_cumulative_rounding() {
        let area = rect(-17, 9, 101, 80);
        let actual = compute_layout(LayoutId::TwoPane, area, &tiles(2), &options(1, 0.5)).unwrap();

        assert_eq!(frames(&actual), [rect(-17, 9, 51, 80), rect(34, 9, 50, 80)]);
        assert_eq!(actual[0].frame.intersection(actual[1].frame), None);
        assert_eq!(
            actual[1].frame.x() + actual[1].frame.width() as i32,
            area.x() + area.width() as i32
        );
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Wide layout.

mod native_wide_layout {
    use tessera_core::geometry::{Insets, Rect};
    use tessera_core::layout::{
        LayoutError, LayoutId, LayoutOptions, Placement, WindowId, WindowTile, compute_layout,
    };

    use crate::layout::rects::rect;

    fn windows(ids: &[u64]) -> Vec<WindowTile> {
        ids.iter()
            .map(|&id| WindowTile {
                window: WindowId::new(id),
            })
            .collect()
    }

    fn placement(id: u64, x: i32, y: i32, width: u32, height: u32) -> Placement {
        Placement {
            window: WindowId::new(id),
            frame: rect(x, y, width, height),
        }
    }

    fn wide(area: Rect, ids: &[u64], options: LayoutOptions) -> Vec<Placement> {
        compute_layout(LayoutId::Wide, area, &windows(ids), &options).expect("valid wide layout")
    }

    #[test]
    fn single_window_fills_area_after_asymmetric_outer_margins() {
        let options = LayoutOptions {
            margins: Insets {
                top: 11,
                right: 13,
                bottom: 17,
                left: 19,
            },
            ..LayoutOptions::default()
        };
        assert_eq!(
            wide(rect(-100, 30, 1000, 800), &[42], options),
            vec![placement(42, -81, 41, 968, 772)]
        );
    }

    #[test]
    fn two_windows_split_top_and_bottom_using_rounded_ratio() {
        let options = LayoutOptions {
            main_pane_ratio: 0.3,
            ..LayoutOptions::default()
        };
        assert_eq!(
            wide(rect(-20, 10, 100, 101), &[9, 2], options),
            vec![
                placement(9, -20, 10, 100, 30),
                placement(2, -20, 40, 100, 71)
            ]
        );
    }

    #[test]
    fn two_windows_change_from_rows_to_columns_when_main_count_increases() {
        let area = rect(0, 0, 2560, 1320);
        let one = LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.4,
            ..LayoutOptions::default()
        };
        let two = LayoutOptions {
            main_pane_count: 2,
            ..one
        };
        assert_eq!(
            wide(area, &[1, 2], one),
            vec![
                placement(1, 0, 0, 2560, 528),
                placement(2, 0, 528, 2560, 792),
            ]
        );
        assert_eq!(
            wide(area, &[1, 2], two),
            vec![
                placement(1, 0, 0, 1280, 1320),
                placement(2, 1280, 0, 1280, 1320),
            ]
        );
    }
    #[test]
    fn secondary_windows_fill_equal_horizontal_columns() {
        assert_eq!(
            wide(
                rect(10, -20, 120, 80),
                &[7, 4, 8, 1],
                LayoutOptions::default()
            ),
            vec![
                placement(7, 10, -20, 120, 40),
                placement(4, 10, 20, 40, 40),
                placement(8, 50, 20, 40, 40),
                placement(1, 90, 20, 40, 40),
            ]
        );
    }

    #[test]
    fn secondary_columns_distribute_remainders_by_rounded_boundaries() {
        let cases = [(10, [3, 4, 3]), (11, [4, 3, 4]), (12, [4, 4, 4])];
        for (width, [first, second, third]) in cases {
            let actual = wide(
                rect(-5, 3, width, 7),
                &[3, 6, 2, 9],
                LayoutOptions::default(),
            );
            assert_eq!(
                actual,
                vec![
                    placement(3, -5, 3, width, 4),
                    placement(6, -5, 7, first, 3),
                    placement(2, -5 + first as i32, 7, second, 3),
                    placement(9, -5 + (first + second) as i32, 7, third, 3),
                ]
            );
        }
    }

    #[test]
    fn multiple_master_columns_and_secondary_columns_keep_window_order() {
        let options = LayoutOptions {
            main_pane_count: 2,
            main_pane_ratio: 0.25,
            ..LayoutOptions::default()
        };
        assert_eq!(
            wide(rect(0, 0, 101, 100), &[5, 1, 4, 2, 3], options),
            vec![
                placement(5, 0, 0, 51, 25),
                placement(1, 51, 0, 50, 25),
                placement(4, 0, 25, 34, 75),
                placement(2, 34, 25, 33, 75),
                placement(3, 67, 25, 34, 75),
            ]
        );
    }

    #[test]
    fn too_narrow_secondary_row_returns_error() {
        assert_eq!(
            compute_layout(
                LayoutId::Wide,
                rect(0, 0, 2, 10),
                &windows(&[1, 2, 3, 4]),
                &LayoutOptions::default()
            ),
            Err(LayoutError::DegenerateGeometry)
        );
    }
}

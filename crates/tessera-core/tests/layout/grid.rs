// SPDX-License-Identifier: GPL-3.0-or-later
//! Grid layout: cell geometry and row/column counts.

mod native_grid_layout {
    use tessera_core::geometry::{Insets, Rect};
    use tessera_core::layout::{
        LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, compute_layout,
        compute_layout_with_margins,
    };

    use crate::layout::geometry::tiles;
    use crate::layout::rects::rect;

    fn options(margins: Insets) -> LayoutOptions {
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            margins,
        }
    }

    fn frames(area: Rect, count: u64) -> Vec<Rect> {
        let windows = tiles(count);
        let actual = compute_layout(LayoutId::Grid, area, &windows, &options(Insets::default()))
            .expect("grid layout should succeed");
        assert_eq!(
            actual
                .iter()
                .map(|placement| placement.window.raw())
                .collect::<Vec<_>>(),
            (1..=count).collect::<Vec<_>>(),
            "placements preserve window order"
        );
        actual
            .into_iter()
            .map(|placement| placement.frame)
            .collect()
    }

    fn right(frame: Rect) -> i32 {
        frame.x() + frame.width() as i32
    }

    fn bottom(frame: Rect) -> i32 {
        frame.y() + frame.height() as i32
    }

    #[test]
    fn four_windows_form_an_even_two_by_two_grid() {
        assert_eq!(
            frames(rect(0, 0, 1000, 800), 4),
            [
                rect(0, 0, 500, 400),
                rect(0, 400, 500, 400),
                rect(500, 0, 500, 400),
                rect(500, 400, 500, 400),
            ]
        );
    }

    #[test]
    fn non_square_counts_distribute_extra_cells_to_later_columns() {
        assert_eq!(
            frames(rect(0, 0, 1000, 800), 3),
            [
                rect(0, 0, 500, 800),
                rect(500, 0, 500, 400),
                rect(500, 400, 500, 400),
            ]
        );
        assert_eq!(
            frames(rect(0, 0, 1000, 800), 5),
            [
                rect(0, 0, 333, 800),
                rect(333, 0, 334, 400),
                rect(333, 400, 334, 400),
                rect(667, 0, 333, 400),
                rect(667, 400, 333, 400),
            ]
        );
    }

    #[test]
    fn odd_cell_dimensions_cover_each_integer_pixel_exactly_once() {
        let area = rect(13, -7, 1001, 803);
        for count in [3, 4, 5, 7, 9] {
            let placed = frames(area, count);
            assert_eq!(placed.len(), count as usize);
            for (index, first) in placed.iter().enumerate() {
                assert_eq!(area.intersection(*first), Some(*first));
                for second in placed.iter().skip(index + 1) {
                    assert!(
                        first.intersection(*second).is_none(),
                        "{first:?} overlaps {second:?} with {count} windows"
                    );
                }
            }
            let covered: u64 = placed
                .iter()
                .map(|frame| u64::from(frame.width()) * u64::from(frame.height()))
                .sum();
            assert_eq!(covered, u64::from(area.width()) * u64::from(area.height()));
        }
    }

    #[test]
    fn outer_margins_and_inner_padding_apply_to_every_grid_cell() {
        let area = rect(10, 20, 301, 201);
        let outer = Insets {
            top: 3,
            right: 5,
            bottom: 7,
            left: 11,
        };
        let options = options(outer);
        let windows = tiles(4);
        let actual = compute_layout_with_margins(LayoutRequest {
            frame_margins: WindowFrameMargins {
                enabled: true,
                smart: false,
                size: 7,
            },
            global_visible_window_count: windows.len(),
            ..LayoutRequest::new(LayoutId::Grid, area, &windows, &options)
        })
        .expect("grid margins should fit");
        let placed: Vec<Rect> = actual
            .into_iter()
            .map(|placement| placement.frame)
            .collect();
        let [top_left, bottom_left, top_right, bottom_right] = placed.as_slice() else {
            panic!("expected four grid cells")
        };

        assert_eq!((top_left.x(), top_left.y()), (28, 30));
        assert_eq!((top_left.width(), top_left.height()), (132, 85));
        assert_eq!((bottom_left.x(), bottom_left.y()), (28, 122));
        assert_eq!((bottom_left.width(), bottom_left.height()), (132, 85));
        assert_eq!((top_right.x(), top_right.y()), (167, 30));
        assert_eq!((top_right.width(), top_right.height()), (132, 85));
        assert_eq!((bottom_right.x(), bottom_right.y()), (167, 122));
        assert_eq!((bottom_right.width(), bottom_right.height()), (132, 85));

        let padded_left = area.x() + outer.left as i32;
        let padded_top = area.y() + outer.top as i32;
        let padded_right = area.x() + area.width() as i32 - outer.right as i32;
        let padded_bottom = area.y() + area.height() as i32 - outer.bottom as i32;
        assert_eq!(top_left.x() - padded_left, 7);
        assert_eq!(top_left.y() - padded_top, 7);
        assert_eq!(padded_right - right(*top_right), 7);
        assert_eq!(padded_bottom - bottom(*bottom_left), 7);
        assert_eq!(top_right.x() - right(*top_left), 7);
        assert_eq!(bottom_left.y() - bottom(*top_left), 7);
        assert_eq!(bottom_right.x() - right(*bottom_left), 7);
        assert_eq!(bottom_right.y() - bottom(*top_right), 7);
    }
}

mod native_grid_row_count {
    use std::collections::BTreeSet;
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

    use crate::layout::rects::rect;

    fn windows(count: usize) -> Vec<WindowTile> {
        (1..=count)
            .map(|id| WindowTile {
                window: WindowId::new(id as u64),
            })
            .collect()
    }

    fn grid_frames(area: Rect, count: usize) -> Vec<Rect> {
        let window_tiles = windows(count);
        compute_layout(
            LayoutId::Grid,
            area,
            &window_tiles,
            &LayoutOptions::default(),
        )
        .expect("layout computation must succeed")
        .into_iter()
        .map(|placement| placement.frame)
        .collect()
    }

    fn grid_row_and_column_counts(frames: &[Rect]) -> (usize, usize) {
        if frames.is_empty() {
            return (0, 0);
        }
        let distinct_y: BTreeSet<i32> = frames.iter().map(|frame| frame.y()).collect();
        let distinct_x: BTreeSet<i32> = frames.iter().map(|frame| frame.x()).collect();
        (distinct_y.len(), distinct_x.len())
    }

    #[test]
    fn grid_n1_has_one_row_and_one_col() {
        let landscape_area = rect(0, 0, 1000, 800);
        let frames_landscape = grid_frames(landscape_area, 1);
        let (rows_landscape, cols_landscape) = grid_row_and_column_counts(&frames_landscape);
        assert_eq!(rows_landscape, 1, "N=1 landscape must have exactly 1 row");
        assert_eq!(cols_landscape, 1, "N=1 landscape must have exactly 1 col");
        assert_eq!(frames_landscape, vec![landscape_area]);

        let portrait_area = rect(0, 0, 800, 1000);
        let frames_portrait = grid_frames(portrait_area, 1);
        let (rows_portrait, cols_portrait) = grid_row_and_column_counts(&frames_portrait);
        assert_eq!(rows_portrait, 1, "N=1 portrait must have exactly 1 row");
        assert_eq!(cols_portrait, 1, "N=1 portrait must have exactly 1 col");
        assert_eq!(frames_portrait, vec![portrait_area]);
    }

    #[test]
    fn grid_n2_rows_and_cols_depend_on_aspect_ratio() {
        // Landscape aspect ratio (width >= height): 1 row, 2 cols
        let landscape_area = rect(0, 0, 1000, 800);
        let frames_landscape = grid_frames(landscape_area, 2);
        let (rows_landscape, cols_landscape) = grid_row_and_column_counts(&frames_landscape);
        assert_eq!(rows_landscape, 1, "N=2 landscape must have 1 row");
        assert_eq!(cols_landscape, 2, "N=2 landscape must have 2 cols");
        assert_eq!(
            frames_landscape,
            vec![rect(0, 0, 500, 800), rect(500, 0, 500, 800)]
        );

        // Square area (width == height >=): 1 row, 2 cols
        let square_area = rect(0, 0, 900, 900);
        let frames_square = grid_frames(square_area, 2);
        let (rows_square, cols_square) = grid_row_and_column_counts(&frames_square);
        assert_eq!(rows_square, 1, "N=2 square must have 1 row");
        assert_eq!(cols_square, 2, "N=2 square must have 2 cols");

        // Portrait aspect ratio (width < height): 2 rows, 1 col
        let portrait_area = rect(0, 0, 800, 1000);
        let frames_portrait = grid_frames(portrait_area, 2);
        let (rows_portrait, cols_portrait) = grid_row_and_column_counts(&frames_portrait);
        assert_eq!(rows_portrait, 2, "N=2 portrait must have 2 rows");
        assert_eq!(cols_portrait, 1, "N=2 portrait must have 1 col");
        assert_eq!(
            frames_portrait,
            vec![rect(0, 0, 800, 500), rect(0, 500, 800, 500)]
        );
    }

    #[test]
    fn grid_n4_has_exactly_two_rows_and_two_cols() {
        let landscape_area = rect(0, 0, 1000, 800);
        let frames_landscape = grid_frames(landscape_area, 4);
        let (rows_landscape, cols_landscape) = grid_row_and_column_counts(&frames_landscape);
        assert_eq!(rows_landscape, 2, "N=4 landscape must have exactly 2 rows");
        assert_eq!(cols_landscape, 2, "N=4 landscape must have exactly 2 cols");

        let portrait_area = rect(0, 0, 800, 1000);
        let frames_portrait = grid_frames(portrait_area, 4);
        let (rows_portrait, cols_portrait) = grid_row_and_column_counts(&frames_portrait);
        assert_eq!(rows_portrait, 2, "N=4 portrait must have exactly 2 rows");
        assert_eq!(cols_portrait, 2, "N=4 portrait must have exactly 2 cols");

        let square_area = rect(0, 0, 1000, 1000);
        let frames_square = grid_frames(square_area, 4);
        let (rows_square, cols_square) = grid_row_and_column_counts(&frames_square);
        assert_eq!(rows_square, 2, "N=4 square must have exactly 2 rows");
        assert_eq!(cols_square, 2, "N=4 square must have exactly 2 cols");
    }

    #[test]
    fn grid_n9_has_exactly_three_rows_and_three_cols() {
        let landscape_area = rect(0, 0, 1200, 900);
        let frames_landscape = grid_frames(landscape_area, 9);
        let (rows_landscape, cols_landscape) = grid_row_and_column_counts(&frames_landscape);
        assert_eq!(rows_landscape, 3, "N=9 landscape must have exactly 3 rows");
        assert_eq!(cols_landscape, 3, "N=9 landscape must have exactly 3 cols");

        let portrait_area = rect(0, 0, 900, 1200);
        let frames_portrait = grid_frames(portrait_area, 9);
        let (rows_portrait, cols_portrait) = grid_row_and_column_counts(&frames_portrait);
        assert_eq!(rows_portrait, 3, "N=9 portrait must have exactly 3 rows");
        assert_eq!(cols_portrait, 3, "N=9 portrait must have exactly 3 cols");

        let square_area = rect(0, 0, 900, 900);
        let frames_square = grid_frames(square_area, 9);
        let (rows_square, cols_square) = grid_row_and_column_counts(&frames_square);
        assert_eq!(rows_square, 3, "N=9 square must have exactly 3 rows");
        assert_eq!(cols_square, 3, "N=9 square must have exactly 3 cols");
    }
}

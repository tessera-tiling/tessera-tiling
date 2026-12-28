// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavior tests for the grid layout.
//!
//! The grid is Tessera's own layout, not one of the reference layouts: every
//! window gets an even share of the area and no window is the main one. A
//! landscape area gets `ceil(sqrt(n))` columns filled top to bottom, one after
//! the other, with the extra rows in the last columns; a portrait area swaps
//! the axes.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, WindowId,
    WindowMinimumSize, WindowTile, compute_layout, compute_layout_with_floors,
};

use crate::layout::rects::rect;

fn windows(count: u64) -> Vec<WindowTile> {
    (1..=count)
        .map(|raw| WindowTile {
            window: WindowId::new(raw),
        })
        .collect()
}

fn options(main_pane_count: usize, main_pane_ratio: f64) -> LayoutOptions {
    LayoutOptions {
        main_pane_count,
        main_pane_ratio,
        margins: Insets::default(),
    }
}

/// The grid frames of `count` windows, in window order.
fn frames(area: Rect, count: u64) -> Vec<Rect> {
    frames_with(area, count, options(1, 0.5))
}

fn frames_with(area: Rect, count: u64, opts: LayoutOptions) -> Vec<Rect> {
    let placements = compute_layout(LayoutId::Grid, area, &windows(count), &opts)
        .expect("grid layout should succeed");
    let ids: Vec<u64> = placements.iter().map(|p| p.window.raw()).collect();
    assert_eq!(ids, (1..=count).collect::<Vec<_>>(), "window order");
    placements.into_iter().map(|p| p.frame).collect()
}

fn with_floors(area: Rect, floors: &[u32]) -> Result<Vec<Rect>, LayoutError> {
    let tiles = windows(floors.len() as u64);
    let opts = options(1, 0.5);
    compute_layout_with_floors(
        LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout: LayoutId::Grid,
            area,
            windows: &tiles,
            options: &opts,
            frame_margins: WindowFrameMargins::default(),
            global_visible_window_count: floors.len(),
            minimum_size: WindowMinimumSize::default(),
            smart_gaps: Default::default(),
            zoomed: false,
            ceiling_widths: &[],
            ceiling_heights: &[],
        },
        floors,
        &[],
    )
    .map(|placements| placements.into_iter().map(|p| p.frame).collect())
}

const LANDSCAPE: (i32, i32, u32, u32) = (0, 0, 1000, 800);

fn landscape() -> Rect {
    let (x, y, width, height) = LANDSCAPE;
    rect(x, y, width, height)
}

#[test]
fn a_single_window_takes_the_whole_area() {
    assert_eq!(frames(landscape(), 1), [rect(0, 0, 1000, 800)]);
}

#[test]
fn two_windows_sit_side_by_side_on_a_landscape_area() {
    assert_eq!(
        frames(landscape(), 2),
        [rect(0, 0, 500, 800), rect(500, 0, 500, 800)]
    );
}

#[test]
fn three_windows_give_the_first_one_a_full_height_column() {
    assert_eq!(
        frames(landscape(), 3),
        [
            rect(0, 0, 500, 800),
            rect(500, 0, 500, 400),
            rect(500, 400, 500, 400),
        ]
    );
}

#[test]
fn four_windows_form_two_by_two_filled_column_by_column() {
    assert_eq!(
        frames(landscape(), 4),
        [
            rect(0, 0, 500, 400),
            rect(0, 400, 500, 400),
            rect(500, 0, 500, 400),
            rect(500, 400, 500, 400),
        ]
    );
}

#[test]
fn five_windows_use_three_columns_with_the_extra_rows_last() {
    assert_eq!(
        frames(landscape(), 5),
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
fn seven_windows_put_the_third_row_in_the_last_column() {
    assert_eq!(
        frames(landscape(), 7),
        [
            rect(0, 0, 333, 400),
            rect(0, 400, 333, 400),
            rect(333, 0, 334, 400),
            rect(333, 400, 334, 400),
            rect(667, 0, 333, 267),
            rect(667, 267, 333, 266),
            rect(667, 533, 333, 267),
        ]
    );
}

#[test]
fn nine_windows_form_three_by_three() {
    let columns = [(0, 333), (333, 334), (667, 333)];
    let rows = [(0, 267), (267, 266), (533, 267)];
    let expected: Vec<Rect> = columns
        .iter()
        .flat_map(|&(x, width)| {
            rows.iter()
                .map(move |&(y, height)| rect(x, y, width, height))
        })
        .collect();
    assert_eq!(frames(landscape(), 9), expected);
}

#[test]
fn a_portrait_area_fills_rows_instead_of_columns() {
    assert_eq!(
        frames(rect(0, 0, 800, 1000), 3),
        [
            rect(0, 0, 800, 500),
            rect(0, 500, 400, 500),
            rect(400, 500, 400, 500),
        ]
    );
}

#[test]
fn a_square_area_is_split_into_columns() {
    assert_eq!(
        frames(rect(0, 0, 900, 900), 2),
        [rect(0, 0, 450, 900), rect(450, 0, 450, 900)]
    );
}

#[test]
fn the_area_origin_is_kept() {
    assert_eq!(
        frames(rect(1920, 40, 1000, 800), 2),
        [rect(1920, 40, 500, 800), rect(2420, 40, 500, 800)]
    );
}

#[test]
fn the_grid_covers_the_area_exactly_for_any_window_count() {
    let areas = [
        rect(0, 0, 1920, 1080),
        rect(0, 0, 1080, 1920),
        rect(0, 0, 1000, 1000),
        rect(13, 7, 1365, 767),
        rect(-1280, 0, 1280, 1024),
    ];
    for area in areas {
        for count in 1..=20u64 {
            let placed = frames(area, count);
            assert_eq!(placed.len(), count as usize, "{area:?} with {count}");
            for frame in &placed {
                assert_eq!(
                    area.intersection(*frame),
                    Some(*frame),
                    "{frame:?} leaves {area:?} with {count} windows"
                );
            }
            for (index, first) in placed.iter().enumerate() {
                for second in placed.iter().skip(index + 1) {
                    assert!(
                        first.intersection(*second).is_none(),
                        "{first:?} overlaps {second:?} in {area:?} with {count} windows"
                    );
                }
            }
            let covered: u64 = placed
                .iter()
                .map(|frame| u64::from(frame.width()) * u64::from(frame.height()))
                .sum();
            assert_eq!(
                covered,
                u64::from(area.width()) * u64::from(area.height()),
                "{area:?} with {count} windows leaves a hole"
            );
        }
    }
}

#[test]
fn the_grid_ignores_the_main_pane_count_and_ratio() {
    let expected = frames(landscape(), 5);
    for opts in [options(3, 0.7), options(5, 0.2), options(2, 1.5)] {
        assert_eq!(frames_with(landscape(), 5, opts), expected, "{opts:?}");
    }
}

#[test]
fn a_column_keeps_the_widest_learned_minimum_of_its_windows() {
    assert_eq!(
        with_floors(landscape(), &[0, 700, 0, 0]),
        Ok(vec![
            rect(0, 0, 700, 400),
            rect(0, 400, 700, 400),
            rect(700, 0, 300, 400),
            rect(700, 400, 300, 400),
        ])
    );
}

#[test]
fn a_portrait_row_keeps_the_learned_minimum_of_each_window() {
    assert_eq!(
        with_floors(rect(0, 0, 800, 1000), &[0, 0, 500]),
        Ok(vec![
            rect(0, 0, 800, 500),
            rect(0, 500, 300, 500),
            rect(300, 500, 500, 500),
        ])
    );
}

#[test]
fn minimums_that_do_not_fit_are_reported_instead_of_overlapping() {
    assert!(
        matches!(with_floors(landscape(), &[600, 600]), Err(error) if error.is_floor_refusal())
    );
}

#[test]
fn an_area_too_small_for_its_cells_is_degenerate() {
    assert_eq!(
        compute_layout(
            LayoutId::Grid,
            rect(0, 0, 2, 1),
            &windows(5),
            &options(1, 0.5)
        ),
        Err(LayoutError::DegenerateGeometry)
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The `adaptive-columns` layout: the column count follows the output width
//! in millimetres, measured or estimated.

use tessera_core::geometry::Rect;
use tessera_core::layout::{
    ADAPTIVE_MAX_COLUMNS, LayoutId, LayoutRequest, OutputWidth, WidthLimits,
    compute_layout_with_floors,
};

use super::common::*;
use crate::layouts::geometry::tiles;
use crate::layouts::rects::rect;

/// The frames of `count` windows on `area` with the given width knowledge.
fn adaptive(
    area: Rect,
    count: u64,
    width: OutputWidth,
    width_limits: WidthLimits,
    floors: &[u32],
    ceilings: &[u32],
) -> Vec<Rect> {
    let windows = tiles(count);
    let opts = options(1, 0.5);
    compute_layout_with_floors(
        LayoutRequest {
            width,
            width_limits,
            ceiling_widths: ceilings,
            ..LayoutRequest::new(LayoutId::AdaptiveColumns, area, &windows, &opts)
        },
        floors,
        &[],
    )
    .expect("adaptive-columns places the windows")
    .into_iter()
    .map(|p| p.frame)
    .collect()
}

fn measured(mm: u32) -> OutputWidth {
    OutputWidth::Measured { mm }
}

#[test]
fn adaptive_columns_is_an_unpaned_layout_keyed_adaptive_columns() {
    assert_eq!(
        LayoutId::from_key("adaptive-columns"),
        Some(LayoutId::AdaptiveColumns)
    );
    assert!(!LayoutId::AdaptiveColumns.is_paned());
    assert_eq!(ADAPTIVE_MAX_COLUMNS, 6);
    assert_eq!(WidthLimits::default().adaptive_min_column_mm, 300);
}

#[test]
fn adaptive_columns_puts_five_windows_in_three_columns_on_a_measured_1190_mm_output() {
    assert_eq!(
        adaptive(
            rect(0, 0, 3840, 1080),
            5,
            measured(1190),
            WidthLimits::default(),
            &[],
            &[]
        ),
        vec![
            rect(0, 0, 1280, 540),
            rect(0, 540, 1280, 540),
            rect(1280, 0, 1280, 540),
            rect(1280, 540, 1280, 540),
            rect(2560, 0, 1280, 1080),
        ]
    );
}

#[test]
fn adaptive_columns_counts_columns_from_the_estimate_when_the_size_is_unknown() {
    // 5120 logical pixels at 96 ppi estimate 1354 mm: four 300 mm columns.
    let area = rect(0, 0, 5120, 1440);
    assert_eq!(
        LayoutRequest::new(LayoutId::AdaptiveColumns, area, &[], &options(1, 0.5)).width,
        OutputWidth::Estimated { mm: 1354 }
    );
    assert_eq!(
        adaptive(
            area,
            4,
            OutputWidth::estimated(5120),
            WidthLimits::default(),
            &[],
            &[]
        ),
        (0..4)
            .map(|column| rect(column * 1280, 0, 1280, 1440))
            .collect::<Vec<_>>()
    );
}

#[test]
fn adaptive_columns_uses_one_to_six_columns_and_never_more_than_the_windows() {
    let area = rect(0, 0, 3000, 1200);
    let columns = |count, width, min| {
        let frames = adaptive(
            area,
            count,
            width,
            WidthLimits {
                adaptive_min_column_mm: min,
                ..WidthLimits::default()
            },
            &[],
            &[],
        );
        let mut xs: Vec<i32> = frames.iter().map(|frame| frame.x()).collect();
        xs.dedup();
        xs.len()
    };
    assert_eq!(columns(3, measured(100), 300), 1);
    assert_eq!(columns(2, measured(1190), 300), 2);
    assert_eq!(columns(8, measured(5000), 300), 6);
    assert_eq!(columns(8, measured(1190), 150), 6);
    assert_eq!(columns(8, measured(1190), 800), 1);
    assert_eq!(columns(8, measured(1600), 800), 2);
}

#[test]
fn adaptive_columns_gives_earlier_columns_the_extra_rows() {
    let frames = adaptive(
        rect(0, 0, 3000, 1200),
        8,
        measured(5000),
        WidthLimits::default(),
        &[],
        &[],
    );
    let heights: Vec<u32> = frames.iter().map(|frame| frame.height()).collect();
    assert_eq!(heights, [600, 600, 600, 600, 1200, 1200, 1200, 1200]);
}

#[test]
fn adaptive_columns_widens_a_column_to_a_width_floor_and_caps_it_at_a_ceiling() {
    let area = rect(0, 0, 3840, 1080);
    let floored = adaptive(
        area,
        3,
        measured(1190),
        WidthLimits::default(),
        &[2000],
        &[],
    );
    assert_eq!(
        floored,
        vec![
            rect(0, 0, 2000, 1080),
            rect(2000, 0, 920, 1080),
            rect(2920, 0, 920, 1080),
        ]
    );
    let capped = adaptive(
        area,
        3,
        measured(1190),
        WidthLimits::default(),
        &[],
        &[1000],
    );
    assert_eq!(capped[0].width(), 1000);
    assert_eq!(
        capped.iter().map(|frame| frame.width()).sum::<u32>(),
        area.width()
    );
}

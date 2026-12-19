// SPDX-License-Identifier: GPL-3.0-or-later
//! Rounding consistency of the layout engine.
//!
//! Every frame the core produces is built from integer pixels. These tests
//! pin that contract: the fractional remainders of a
//! division must add up to the screen boundary, and no coordinate may carry a
//! floating-point fraction.

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

fn tiles(count: u64) -> Vec<WindowTile> {
    (1..=count)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect()
}

fn options(main_pane_ratio: f64) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio,
        ..LayoutOptions::default()
    }
}

#[test]
fn fractional_remainders_sum_exactly_to_the_screen_boundary() {
    let areas = [
        Rect::new(0, 0, 1000, 700).expect("non-empty area"),
        Rect::new(50, 100, 1920, 1080).expect("non-empty area"),
        Rect::new(-100, -50, 1366, 768).expect("non-empty area"),
        Rect::new(7, 13, 1921, 1081).expect("non-empty area"),
    ];

    for area in areas {
        for count in 2..=13 {
            // Every window in the main pane, so the span is divided evenly.
            let even = LayoutOptions {
                main_pane_count: count,
                ..options(0.5)
            };
            // The column layout splits the width; the parts must add up to the
            // screen width and must not differ from each other by more than
            // one pixel.
            let columns = compute_layout(LayoutId::Column, area, &tiles(count as u64), &even)
                .expect("Column layout must succeed");
            let mut width_sum: u32 = 0;
            let mut x = area.x();
            for placement in &columns {
                assert_eq!(
                    placement.frame.x(),
                    x,
                    "columns must share exact boundaries"
                );
                assert_eq!(placement.frame.height(), area.height());
                width_sum += placement.frame.width();
                x += placement.frame.width() as i32;
            }
            assert_eq!(
                width_sum,
                area.width(),
                "column widths must sum exactly to the screen width"
            );
            assert_eq!(x, area.x() + area.width() as i32);

            // The row layout splits the height; same contract.
            let rows = compute_layout(LayoutId::Row, area, &tiles(count as u64), &even)
                .expect("Row layout must succeed");
            let mut height_sum: u32 = 0;
            let mut y = area.y();
            for placement in &rows {
                assert_eq!(placement.frame.y(), y, "rows must share exact boundaries");
                assert_eq!(placement.frame.width(), area.width());
                height_sum += placement.frame.height();
                y += placement.frame.height() as i32;
            }
            assert_eq!(
                height_sum,
                area.height(),
                "row heights must sum exactly to the screen height"
            );
            assert_eq!(y, area.y() + area.height() as i32);

            // Every part stays within one pixel of the others, so no window is
            // starved by the rounding.
            let widths = columns.iter().map(|p| p.frame.width());
            let heights = rows.iter().map(|p| p.frame.height());
            let (min_w, max_w) = (widths.clone().min().unwrap(), widths.max().unwrap());
            let (min_h, max_h) = (heights.clone().min().unwrap(), heights.max().unwrap());
            assert!(
                max_w - min_w <= 1,
                "column widths must spread the remainder evenly"
            );
            assert!(
                max_h - min_h <= 1,
                "row heights must spread the remainder evenly"
            );
        }
    }
}

#[test]
fn four_column_layout_keeps_cumulative_quarters_inside_the_area() {
    let areas = [
        Rect::new(0, 0, 1366, 768).expect("non-empty area"),
        Rect::new(0, 0, 1921, 1081).expect("non-empty area"),
        Rect::new(15, 23, 1025, 769).expect("non-empty area"),
    ];

    for area in areas {
        // Cumulative edges `round(i * width / 4)` give every column a width of
        // `floor(width / 4)` or `ceil(width / 4)`, and the columns tile the area.
        let low = area.width() / 4;
        let high = low + u32::from(area.width() % 4 != 0);

        for layout in [LayoutId::FourColumnLeft, LayoutId::FourColumnRight] {
            for count in 1..=6 {
                let placements = compute_layout(layout, area, &tiles(count as u64), &options(0.5))
                    .expect("FourColumn layout must succeed");
                let mut columns: Vec<(i32, u32)> = placements
                    .iter()
                    .map(|p| (p.frame.x(), p.frame.width()))
                    .collect();
                columns.sort_unstable();
                columns.dedup();
                if count >= 4 {
                    let mut edge = area.x();
                    for (x, width) in &columns {
                        assert_eq!(*x, edge, "columns are contiguous");
                        edge += *width as i32;
                    }
                    assert_eq!(
                        edge,
                        area.x() + area.width() as i32,
                        "columns cover the area exactly"
                    );
                }
                for placement in &placements {
                    let width = placement.frame.width();
                    assert!(
                        (low..=high).contains(&width),
                        "column width {width} must be floor or ceil of a quarter"
                    );
                    let right = placement.frame.x() + width as i32;
                    assert!(
                        placement.frame.x() >= area.x() && right <= area.x() + area.width() as i32,
                        "four-column frames stay inside the work area"
                    );
                }
            }
        }
    }
}

#[test]
fn rounding_does_not_depend_on_the_area_origin() {
    let areas = [
        Rect::new(0, 0, 1366, 768).expect("non-empty area"),
        Rect::new(0, 0, 1921, 1081).expect("non-empty area"),
    ];
    let layouts = [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::Grid,
        LayoutId::Bsp,
    ];

    for area in areas {
        let origin = Rect::new(37, -19, area.width(), area.height()).expect("non-empty area");
        for layout in layouts {
            for count in 1..=6 {
                let base = compute_layout(layout, area, &tiles(count as u64), &options(0.5))
                    .expect("layout computation must succeed");
                let moved = compute_layout(layout, origin, &tiles(count as u64), &options(0.5))
                    .expect("layout computation must succeed");
                assert_eq!(base.len(), moved.len());
                for (base_frame, moved_frame) in
                    base.iter().zip(&moved).map(|(a, b)| (a.frame, b.frame))
                {
                    assert_eq!(
                        moved_frame.x(),
                        base_frame.x() + origin.x(),
                        "{layout:?} must round the same way at any origin"
                    );
                    assert_eq!(
                        moved_frame.y(),
                        base_frame.y() + origin.y(),
                        "{layout:?} must round the same way at any origin"
                    );
                    assert_eq!(moved_frame.width(), base_frame.width());
                    assert_eq!(moved_frame.height(), base_frame.height());
                }
            }
        }
    }
}

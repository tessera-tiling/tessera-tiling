// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use crate::native_layout::rects::rect;

fn single_window(id: u64) -> [WindowTile; 1] {
    [WindowTile {
        window: WindowId::new(id),
    }]
}

fn assert_single_window_gets_full_area(layout: LayoutId, margins: Insets) {
    let area = rect(50, 75, 1600, 900);
    let windows = single_window(42);
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins,
    };

    let placements = compute_layout(layout, area, &windows, &options)
        .expect("layout computation should succeed for single window");

    assert_eq!(placements.len(), 1);
    assert_eq!(placements[0].window, WindowId::new(42));

    let expected_frame = area.inset(margins).expect("insets must fit area");
    assert_eq!(placements[0].frame, expected_frame);
}

#[test]
fn single_window_tall_receives_full_work_area_without_margins() {
    assert_single_window_gets_full_area(LayoutId::Tall, Insets::default());
}

#[test]
fn single_window_tall_receives_full_work_area_minus_margins() {
    assert_single_window_gets_full_area(
        LayoutId::Tall,
        Insets {
            top: 10,
            right: 15,
            bottom: 20,
            left: 25,
        },
    );
}

#[test]
fn single_window_wide_receives_full_work_area_without_margins() {
    assert_single_window_gets_full_area(LayoutId::Wide, Insets::default());
}

#[test]
fn single_window_wide_receives_full_work_area_minus_margins() {
    assert_single_window_gets_full_area(
        LayoutId::Wide,
        Insets {
            top: 8,
            right: 16,
            bottom: 24,
            left: 32,
        },
    );
}

#[test]
fn single_window_grid_receives_full_work_area_without_margins() {
    assert_single_window_gets_full_area(LayoutId::Grid, Insets::default());
}

#[test]
fn single_window_grid_receives_full_work_area_minus_margins() {
    assert_single_window_gets_full_area(
        LayoutId::Grid,
        Insets {
            top: 12,
            right: 14,
            bottom: 16,
            left: 18,
        },
    );
}

#[test]
fn single_window_full_receives_full_work_area_without_margins() {
    assert_single_window_gets_full_area(LayoutId::Maximized, Insets::default());
}

#[test]
fn single_window_full_receives_full_work_area_minus_margins() {
    assert_single_window_gets_full_area(
        LayoutId::Maximized,
        Insets {
            top: 15,
            right: 25,
            bottom: 35,
            left: 45,
        },
    );
}

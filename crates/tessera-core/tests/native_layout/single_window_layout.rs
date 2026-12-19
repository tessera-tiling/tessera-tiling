// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, compute_layout};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn single_window_frame(layout: LayoutId) -> Rect {
    let area = rect(13, -7, 1001, 803);
    let windows = tiles(1);
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    };

    let placements = compute_layout(layout, area, &windows, &options)
        .expect("layout should place its only window");
    assert_eq!(placements.len(), 1);
    assert_eq!(placements[0].window, WindowId::new(1));
    placements[0].frame
}

#[test]
fn tall_layout_assigns_single_window_entire_usable_work_area() {
    let area = rect(13, -7, 1001, 803);
    assert_eq!(single_window_frame(LayoutId::Tall), area);
}

#[test]
fn wide_layout_assigns_single_window_entire_usable_work_area() {
    let area = rect(13, -7, 1001, 803);
    assert_eq!(single_window_frame(LayoutId::Wide), area);
}

#[test]
fn full_layout_assigns_single_window_entire_usable_work_area() {
    let area = rect(13, -7, 1001, 803);
    assert_eq!(single_window_frame(LayoutId::Maximized), area);
}

#[test]
fn grid_layout_assigns_single_window_entire_usable_work_area() {
    let area = rect(13, -7, 1001, 803);
    assert_eq!(single_window_frame(LayoutId::Grid), area);
}

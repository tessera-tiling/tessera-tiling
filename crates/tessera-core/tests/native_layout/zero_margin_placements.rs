// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, compute_layout,
    compute_layout_with_margins,
};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::{RectEdges, rect};

fn zero_margin_options() -> LayoutOptions {
    LayoutOptions {
        margins: Insets::default(),
        ..LayoutOptions::default()
    }
}

const TEST_LAYOUTS: &[LayoutId] = &[
    LayoutId::Tall,
    LayoutId::Wide,
    LayoutId::Grid,
    LayoutId::Maximized,
];

#[test]
fn zero_margin_leftmost_window_placement_has_x_equal_to_work_area_x() {
    let work_area = rect(40, 60, 1920, 1080);

    for &layout in TEST_LAYOUTS {
        for count in 1..=6 {
            let windows = tiles(count);
            let placements = compute_layout(layout, work_area, &windows, &zero_margin_options())
                .unwrap_or_else(|e| panic!("layout {layout:?} failed: {e:?}"));

            let leftmost = placements
                .iter()
                .min_by_key(|p| p.frame.x())
                .expect("must produce placements");

            assert_eq!(
                leftmost.frame.x(),
                work_area.x(),
                "leftmost window in {layout:?} with {count} windows must align with work_area.x"
            );
        }
    }
}

#[test]
fn zero_margin_topmost_window_placement_has_y_equal_to_work_area_y() {
    let work_area = rect(40, 60, 1920, 1080);

    for &layout in TEST_LAYOUTS {
        for count in 1..=6 {
            let windows = tiles(count);
            let placements = compute_layout(layout, work_area, &windows, &zero_margin_options())
                .unwrap_or_else(|e| panic!("layout {layout:?} failed: {e:?}"));

            let topmost = placements
                .iter()
                .min_by_key(|p| p.frame.y())
                .expect("must produce placements");

            assert_eq!(
                topmost.frame.y(),
                work_area.y(),
                "topmost window in {layout:?} with {count} windows must align with work_area.y"
            );
        }
    }
}

#[test]
fn zero_margin_rightmost_window_placement_has_right_equal_to_work_area_right() {
    let work_area = rect(40, 60, 1920, 1080);

    for &layout in TEST_LAYOUTS {
        for count in 1..=6 {
            let windows = tiles(count);
            let placements = compute_layout(layout, work_area, &windows, &zero_margin_options())
                .unwrap_or_else(|e| panic!("layout {layout:?} failed: {e:?}"));

            let rightmost = placements
                .iter()
                .max_by_key(|p| p.frame.right())
                .expect("must produce placements");

            assert_eq!(
                rightmost.frame.right(),
                work_area.right(),
                "rightmost window in {layout:?} with {count} windows must align with work_area.right"
            );
        }
    }
}

#[test]
fn zero_margin_bottommost_window_placement_has_bottom_equal_to_work_area_bottom() {
    let work_area = rect(40, 60, 1920, 1080);

    for &layout in TEST_LAYOUTS {
        for count in 1..=6 {
            let windows = tiles(count);
            let placements = compute_layout(layout, work_area, &windows, &zero_margin_options())
                .unwrap_or_else(|e| panic!("layout {layout:?} failed: {e:?}"));

            let bottommost = placements
                .iter()
                .max_by_key(|p| p.frame.bottom())
                .expect("must produce placements");

            assert_eq!(
                bottommost.frame.bottom(),
                work_area.bottom(),
                "bottommost window in {layout:?} with {count} windows must align with work_area.bottom"
            );
        }
    }
}

#[test]
fn zero_margin_with_explicit_frame_margins_zero_covers_all_four_boundaries() {
    let work_area = rect(-100, -200, 2560, 1440);
    let frame_margins = WindowFrameMargins {
        enabled: true,
        smart: false,
        size: 0,
    };

    let windows = tiles(4);
    let placements = compute_layout_with_margins(LayoutRequest {
        frame_margins,
        global_visible_window_count: 4,
        ..LayoutRequest::new(LayoutId::Tall, work_area, &windows, &zero_margin_options())
    })
    .expect("compute_layout_with_margins should succeed");

    let leftmost = placements.iter().min_by_key(|p| p.frame.x()).unwrap();
    let topmost = placements.iter().min_by_key(|p| p.frame.y()).unwrap();
    let rightmost = placements.iter().max_by_key(|p| p.frame.right()).unwrap();
    let bottommost = placements.iter().max_by_key(|p| p.frame.bottom()).unwrap();

    assert_eq!(leftmost.frame.x(), work_area.x());
    assert_eq!(topmost.frame.y(), work_area.y());
    assert_eq!(rightmost.frame.right(), work_area.right());
    assert_eq!(bottommost.frame.bottom(), work_area.bottom());
}

// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn options() -> LayoutOptions {
    LayoutOptions {
        margins: Insets::default(),
        ..LayoutOptions::default()
    }
}

fn assert_non_negative(layout: LayoutId, work_area: Rect, count: u64) {
    let windows = tiles(count);
    let placements = match compute_layout(layout, work_area, &windows, &options()) {
        Ok(placements) => placements,
        // Stateless BSP repeatedly halves one frame and cannot fit every count
        // in a finite u32-sized area; it returns no placements in that case.
        Err(tessera_core::layout::LayoutError::DegenerateGeometry) if layout == LayoutId::Bsp => {
            return;
        }
        Err(error) => panic!("{layout:?} with {count} windows: {error}"),
    };

    if layout != LayoutId::Floating {
        assert_eq!(
            placements.len(),
            windows.len(),
            "{layout:?} with {count} windows"
        );
    }
    for placement in placements {
        assert!(
            placement.frame.x() >= 0,
            "{layout:?} with {count} windows produced negative x: {:?}",
            placement.frame
        );
        assert!(
            placement.frame.y() >= 0,
            "{layout:?} with {count} windows produced negative y: {:?}",
            placement.frame
        );
    }
}

#[test]
fn placements_have_non_negative_x_and_y_for_non_negative_work_areas() {
    for layout in LayoutId::ALL {
        assert_non_negative(layout, rect(0, 0, 1_000_000_000, 1_000_000_000), 8);
        assert_non_negative(layout, rect(137, 251, 1_000_000_000, 1_000_000_000), 8);
    }
}

#[test]
fn non_negative_coordinates_hold_for_window_counts_one_through_one_hundred() {
    for layout in LayoutId::ALL {
        for count in 1..=100 {
            assert_non_negative(layout, rect(137, 251, 1_000_000_000, 1_000_000_000), count);
        }
    }
}

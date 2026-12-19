// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout,
};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

#[test]
fn outer_margins_exceeding_work_area_return_empty_area_without_panicking() {
    for margins in [
        Insets {
            top: 0,
            right: 0,
            bottom: 0,
            left: 11,
        },
        Insets {
            top: 21,
            right: 0,
            bottom: 0,
            left: 0,
        },
        Insets {
            top: 0,
            right: 11,
            bottom: 0,
            left: 0,
        },
        Insets {
            top: 0,
            right: 0,
            bottom: 21,
            left: 0,
        },
    ] {
        let options = LayoutOptions {
            margins,
            ..LayoutOptions::default()
        };

        assert_eq!(
            compute_layout(LayoutId::Maximized, rect(0, 0, 10, 20), &tiles(1), &options),
            Err(LayoutError::EmptyArea)
        );
    }
}

#[test]
fn layouts_reject_work_areas_reduced_to_degenerate_geometry_without_panicking() {
    let windows = tiles(1);
    let options = LayoutOptions {
        margins: Insets {
            top: 0,
            right: 5,
            bottom: 0,
            left: 5,
        },
        ..LayoutOptions::default()
    };

    for layout in [LayoutId::Maximized, LayoutId::Tall, LayoutId::Column] {
        assert_eq!(
            compute_layout(layout, rect(0, 0, 10, 20), &windows, &options),
            Err(LayoutError::EmptyArea),
            "{layout:?}"
        );
    }

    let split_windows = [
        windows[0],
        WindowTile {
            window: WindowId::new(2),
        },
    ];
    assert_eq!(
        compute_layout(
            LayoutId::Tall,
            rect(0, 0, 1, 20),
            &split_windows,
            &LayoutOptions::default()
        ),
        Err(LayoutError::DegenerateGeometry)
    );
}

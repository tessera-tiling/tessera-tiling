// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    compute_layout, compute_layout_with_floors, LayoutError, LayoutId, LayoutOptions,
    LayoutRequest, WindowFrameMargins, WindowMinimumSize, WindowTile,
};

const WINDOW_COUNT: u64 = 100;

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn options() -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    }
}

fn placements(
    layout: LayoutId,
    area: Rect,
    windows: &[WindowTile],
) -> Vec<tessera_core::layout::Placement> {
    compute_layout(layout, area, windows, &options()).expect("layout should handle 100 windows")
}
#[test]
fn uncapped_layout_preserves_reference_frames() {
    let windows = tiles(WINDOW_COUNT);
    let area = rect(0, 0, 3840, 2160);
    let options = options();
    let zeros = vec![0; windows.len()];
    for layout in LayoutId::ALL {
        let request = LayoutRequest::new(layout, area, &windows, &options);
        let reference = compute_layout_with_floors(request, &[], &[]);
        if layout == LayoutId::Bsp {
            assert_eq!(reference, Err(LayoutError::DegenerateGeometry));
        } else {
            assert!(reference.is_ok(), "{layout:?}: {reference:?}");
        }
        let mut zero_request = request;
        zero_request.ceiling_widths = &zeros;
        zero_request.ceiling_heights = &zeros;
        assert_eq!(
            compute_layout_with_floors(zero_request, &[], &[]),
            reference,
            "{layout:?}"
        );
    }
}

#[test]
fn tall_layout_places_100_windows_without_recursion_or_stack_overflow() {
    let windows = tiles(WINDOW_COUNT);
    let area = rect(0, 0, 1000, 1000);
    let actual = placements(LayoutId::Tall, area, &windows);

    assert_eq!(actual.len(), WINDOW_COUNT as usize);
    for (placement, window) in actual.iter().zip(&windows) {
        assert_eq!(placement.window, window.window);
        assert_eq!(area.intersection(placement.frame), Some(placement.frame));
    }
}

#[test]
fn wide_layout_places_100_windows_without_panicking() {
    let windows = tiles(WINDOW_COUNT);
    let area = rect(0, 0, 1000, 1000);
    let actual = placements(LayoutId::Wide, area, &windows);

    assert_eq!(actual.len(), WINDOW_COUNT as usize);
    for (placement, window) in actual.iter().zip(&windows) {
        assert_eq!(placement.window, window.window);
        assert_eq!(area.intersection(placement.frame), Some(placement.frame));
    }
}

#[test]
fn grid_layout_tiles_100_windows_in_exact_10_by_10_bounds() {
    let windows = tiles(WINDOW_COUNT);
    let area = rect(17, 23, 1000, 1000);
    let actual = placements(LayoutId::Grid, area, &windows);

    assert_eq!(actual.len(), WINDOW_COUNT as usize);
    for (index, placement) in actual.iter().enumerate() {
        let column = index / 10;
        let row = index % 10;
        assert_eq!(placement.window, windows[index].window);
        assert_eq!(
            placement.frame,
            rect(17 + column as i32 * 100, 23 + row as i32 * 100, 100, 100)
        );
        assert_eq!(area.intersection(placement.frame), Some(placement.frame));
    }
}

#[test]
fn minimum_dimensions_expand_one_pixel_frames_without_underflow() {
    let windows = tiles(1);
    let options = options();
    let request = LayoutRequest {
        width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
        width_limits: tessera_core::layout::WidthLimits::DEFAULT,
        layout: LayoutId::Grid,
        area: rect(0, 0, 10, 10),
        windows: &windows,
        options: &options,
        frame_margins: WindowFrameMargins::default(),
        global_visible_window_count: windows.len(),
        minimum_size: WindowMinimumSize {
            width: 1,
            height: 1,
        },
        smart_gaps: Default::default(),
        zoomed: false,

        ceiling_widths: &[],
        ceiling_heights: &[],
    };
    let actual =
        compute_layout_with_floors(request, &[], &[]).expect("one-pixel minimum should fit");

    assert_eq!(actual.len(), 1);
    assert_eq!(actual[0].frame, rect(0, 0, 10, 10));
}

#[test]
fn minimum_dimensions_that_cannot_fit_return_geometry_error() {
    let windows = tiles(1);
    let options = options();
    let request = LayoutRequest {
        width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
        width_limits: tessera_core::layout::WidthLimits::DEFAULT,
        layout: LayoutId::Grid,
        area: rect(0, 0, 1, 1),
        windows: &windows,
        options: &options,
        frame_margins: WindowFrameMargins::default(),
        global_visible_window_count: windows.len(),
        minimum_size: WindowMinimumSize {
            width: 2,
            height: 2,
        },
        smart_gaps: Default::default(),
        zoomed: false,

        ceiling_widths: &[],
        ceiling_heights: &[],
    };

    assert_eq!(
        compute_layout_with_floors(request, &[], &[]),
        Err(LayoutError::DegenerateGeometry)
    );
}

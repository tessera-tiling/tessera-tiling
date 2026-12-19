// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, WindowFrameMargins, WindowTile,
    compute_layout_with_floors,
};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn options(margins: Insets) -> LayoutOptions {
    LayoutOptions {
        margins,
        ..LayoutOptions::default()
    }
}

fn compute(
    layout: LayoutId,
    area: Rect,
    windows: &[WindowTile],
    options: &LayoutOptions,
    frame_margins: WindowFrameMargins,
) -> Result<Vec<tessera_core::layout::Placement>, LayoutError> {
    compute_layout_with_floors(
        tessera_core::layout::LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout,
            area,
            windows,
            options,
            frame_margins,
            global_visible_window_count: windows.len(),
            minimum_size: Default::default(),
            smart_gaps: Default::default(),
            zoomed: false,
            ceiling_widths: &[],
            ceiling_heights: &[],
        },
        &[],
        &[],
    )
}

fn frame_margins(size: u32) -> WindowFrameMargins {
    WindowFrameMargins {
        enabled: true,
        smart: false,
        size,
    }
}

#[test]
fn inner_padding_exceeding_window_dimensions_returns_degenerate_geometry() {
    let windows = tiles(1);
    assert_eq!(
        compute(
            LayoutId::Column,
            rect(0, 0, 100, 3),
            &windows,
            &options(Insets::default()),
            frame_margins(2),
        ),
        Err(LayoutError::DegenerateGeometry)
    );
}

#[test]
fn padding_equal_to_available_space_returns_error_without_underflow() {
    let windows = tiles(1);
    assert_eq!(
        compute(
            LayoutId::Column,
            rect(0, 0, 20, 10),
            &windows,
            &options(Insets {
                top: 0,
                right: 10,
                bottom: 0,
                left: 10,
            }),
            frame_margins(0),
        ),
        Err(LayoutError::EmptyArea)
    );
}

#[test]
fn excessive_inner_padding_with_multiple_windows_never_panics_or_wraps() {
    let windows = tiles(4);
    for size in [3, u32::MAX] {
        let result = compute(
            LayoutId::Column,
            rect(0, 0, 100, 3),
            &windows,
            &options(Insets::default()),
            frame_margins(size),
        );
        assert!(matches!(
            result,
            Err(LayoutError::DegenerateGeometry | LayoutError::EmptyArea)
        ));
    }
}

#[test]
fn small_inner_padding_increments_scale_window_margins_symmetrically() {
    let windows = tiles(3);
    let mut previous = None;
    for size in 1..=4 {
        let placements = compute(
            LayoutId::Column,
            rect(0, 0, 101, 80),
            &windows,
            &options(Insets::default()),
            frame_margins(size),
        )
        .expect("small padding must leave valid frames");
        assert_eq!(placements.len(), 3);
        let first = placements.first().expect("three placements").frame;
        let last = placements.last().expect("three placements").frame;
        let outer_left = first.x() as u32;
        let outer_right = 101 - (last.x() as u32 + last.width());
        assert_eq!(outer_left, size);
        assert_eq!(outer_right, size);
        if let Some((previous_size, previous_left, previous_right)) = previous {
            assert_eq!(outer_left - previous_left, size - previous_size);
            assert_eq!(outer_right - previous_right, size - previous_size);
        }
        previous = Some((size, outer_left, outer_right));
    }
}

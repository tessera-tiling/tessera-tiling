// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixtures shared by the layout-family test modules.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins, WindowId,
    WindowMinimumSize, WindowTile, compute_layout, compute_layout_with_floors,
};

use crate::layouts::rects::rect;

/// The constrained computation with no width floors.
pub fn compute_layout_with_constraints(
    layout: LayoutId,
    area: Rect,
    windows: &[WindowTile],
    options: &LayoutOptions,
    frame_margins: WindowFrameMargins,
    global_visible_window_count: usize,
    minimum_size: WindowMinimumSize,
) -> Result<Vec<Placement>, LayoutError> {
    compute_layout_with_floors(
        LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout,
            area,
            windows,
            options,
            frame_margins,
            global_visible_window_count,
            minimum_size,
            smart_gaps: Default::default(),
            zoomed: false,
            ceiling_widths: &[],
            ceiling_heights: &[],
        },
        &[],
        &[],
    )
}

/// The two-pane family: layouts where one window fills the area and a ratio-split
/// secondary pane degenerates the same way.
pub const SPLIT_PANE_LAYOUTS: [LayoutId; 5] = [
    LayoutId::Tall,
    LayoutId::TallRight,
    LayoutId::Wide,
    LayoutId::TwoPane,
    LayoutId::TwoPaneRight,
];

/// Every layout that computes frames from the work area alone.
pub fn tiling_layout_ids() -> impl Iterator<Item = LayoutId> {
    LayoutId::ALL
        .into_iter()
        .filter(|layout| *layout != LayoutId::Floating)
}

pub fn placement(raw: u64, x: i32, y: i32, width: u32, height: u32) -> Placement {
    Placement {
        window: WindowId::new(raw),
        frame: rect(x, y, width, height),
    }
}

pub fn options(count: usize, ratio: f64) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: count,
        main_pane_ratio: ratio,
        margins: Insets::default(),
    }
}

pub fn place(
    layout: LayoutId,
    area: Rect,
    tiles: &[WindowTile],
    opts: LayoutOptions,
) -> Vec<Placement> {
    compute_layout(layout, area, tiles, &opts).expect("layout should succeed")
}

pub fn assert_inside(area: Rect, placements: &[Placement]) {
    for placement in placements {
        assert_eq!(
            area.intersection(placement.frame),
            Some(placement.frame),
            "frame {:?} must be inside {:?}",
            placement.frame,
            area
        );
    }
}

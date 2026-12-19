// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, translate_frame};
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, WindowId, WindowMinimumSize,
    WindowTile, compute_layout_with_floors,
};

use crate::native_layout::rects::rect;

fn request<'a>(
    window: &'a [WindowTile],
    options: &'a LayoutOptions,
    minimum_size: WindowMinimumSize,
) -> LayoutRequest<'a> {
    LayoutRequest {
        width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
        width_limits: tessera_core::layout::WidthLimits::DEFAULT,
        layout: LayoutId::Maximized,
        area: rect(0, 0, 100, 80),
        windows: window,
        options,
        frame_margins: WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 20,
        },
        global_visible_window_count: 1,
        minimum_size,
        smart_gaps: Default::default(),
        zoomed: false,
        ceiling_widths: &[],
        ceiling_heights: &[],
    }
}

fn single_window() -> [WindowTile; 1] {
    [WindowTile {
        window: WindowId::new(1),
    }]
}

#[test]
fn tiled_width_does_not_shrink_below_configured_minimum() {
    let windows = single_window();
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    };
    let placements = compute_layout_with_floors(
        request(
            &windows,
            &options,
            WindowMinimumSize {
                width: 70,
                height: 1,
            },
        ),
        &[],
        &[],
    )
    .expect("minimum width fits work area");

    assert_eq!(placements[0].frame.width(), 70);
}

#[test]
fn tiled_height_does_not_shrink_below_configured_minimum() {
    let windows = single_window();
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    };
    let placements = compute_layout_with_floors(
        request(
            &windows,
            &options,
            WindowMinimumSize {
                width: 1,
                height: 50,
            },
        ),
        &[],
        &[],
    )
    .expect("minimum height fits work area");

    assert_eq!(placements[0].frame.height(), 50);
}

#[test]
fn translated_frame_dimensions_clamp_to_available_work_area() {
    let frame = rect(-20, -10, 400, 300);
    let target = rect(10, 20, 120, 80);

    let translated = translate_frame(frame, &[], target);

    assert_eq!(translated.width(), 120);
    assert_eq!(translated.height(), 80);
    assert_eq!(translated.x(), 10);
    assert_eq!(translated.y(), 20);
}

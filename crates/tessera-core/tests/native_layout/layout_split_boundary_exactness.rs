// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, compute_layout,
    compute_layout_with_margins,
};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

#[test]
fn tall_layout_zero_padding_boundary_exactness() {
    let displays = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1000, 800),
        rect(-50, 25, 2560, 1440),
        rect(13, 17, 1366, 768),
    ];
    let ratios = [0.25, 0.33, 0.5, 0.66, 0.75];

    for display in displays {
        for &ratio in &ratios {
            let options = LayoutOptions {
                main_pane_count: 1,
                main_pane_ratio: ratio,
                ..LayoutOptions::default()
            };

            for window_count in 2..=5 {
                let windows = tiles(window_count);
                let placements = compute_layout(LayoutId::Tall, display, &windows, &options)
                    .expect("tall layout computation should succeed");

                let master = &placements[0];
                let master_right = master.frame.x() + master.frame.width() as i32;

                for secondary in &placements[1..] {
                    assert_eq!(
                        master_right,
                        secondary.frame.x(),
                        "master right coordinate must equal secondary left coordinate with 0 padding (display: {:?}, ratio: {}, window_count: {})",
                        display,
                        ratio,
                        window_count
                    );
                }
            }
        }
    }
}

#[test]
fn tall_layout_padded_split_boundary_exactness() {
    let displays = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1000, 800),
        rect(-30, 40, 2560, 1440),
        rect(15, 25, 1280, 800),
    ];
    let paddings = [1, 2, 7, 8, 10, 15, 20, 32];
    let ratios = [0.3, 0.5, 0.7];

    for display in displays {
        for &p in &paddings {
            let margins = WindowFrameMargins {
                enabled: true,
                smart: false,
                size: p,
            };

            for &ratio in &ratios {
                let options = LayoutOptions {
                    main_pane_count: 1,
                    main_pane_ratio: ratio,
                    ..LayoutOptions::default()
                };

                for window_count in 2..=4 {
                    let windows = tiles(window_count);
                    let placements = compute_layout_with_margins(LayoutRequest {
                        frame_margins: margins,
                        global_visible_window_count: windows.len(),
                        ..LayoutRequest::new(LayoutId::Tall, display, &windows, &options)
                    })
                    .expect("padded tall layout computation should succeed");

                    let master = &placements[0];
                    let expected_stack_x =
                        master.frame.x() + master.frame.width() as i32 + p as i32;

                    for secondary in &placements[1..] {
                        assert_eq!(
                            secondary.frame.x(),
                            expected_stack_x,
                            "secondary stack.x must equal master.x + master.width + P (P: {}, display: {:?}, ratio: {})",
                            p,
                            display,
                            ratio
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn wide_layout_zero_padding_boundary_exactness() {
    let displays = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1000, 800),
        rect(-50, 25, 2560, 1440),
        rect(23, 31, 1366, 768),
    ];
    let ratios = [0.25, 0.33, 0.5, 0.66, 0.75];

    for display in displays {
        for &ratio in &ratios {
            let options = LayoutOptions {
                main_pane_count: 1,
                main_pane_ratio: ratio,
                ..LayoutOptions::default()
            };

            for window_count in 2..=5 {
                let windows = tiles(window_count);
                let placements = compute_layout(LayoutId::Wide, display, &windows, &options)
                    .expect("wide layout computation should succeed");

                let master = &placements[0];
                let master_bottom = master.frame.y() + master.frame.height() as i32;

                for secondary in &placements[1..] {
                    assert_eq!(
                        master_bottom,
                        secondary.frame.y(),
                        "master bottom coordinate must equal secondary top coordinate with 0 padding in Wide (display: {:?}, ratio: {}, window_count: {})",
                        display,
                        ratio,
                        window_count
                    );
                }
            }
        }
    }
}

#[test]
fn wide_layout_padded_split_boundary_exactness() {
    let displays = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1000, 800),
        rect(-30, 40, 2560, 1440),
        rect(15, 25, 1280, 800),
    ];
    let paddings = [1, 2, 7, 8, 10, 15, 20, 32];
    let ratios = [0.3, 0.5, 0.7];

    for display in displays {
        for &p in &paddings {
            let margins = WindowFrameMargins {
                enabled: true,
                smart: false,
                size: p,
            };

            for &ratio in &ratios {
                let options = LayoutOptions {
                    main_pane_count: 1,
                    main_pane_ratio: ratio,
                    ..LayoutOptions::default()
                };

                for window_count in 2..=4 {
                    let windows = tiles(window_count);
                    let placements = compute_layout_with_margins(LayoutRequest {
                        frame_margins: margins,
                        global_visible_window_count: windows.len(),
                        ..LayoutRequest::new(LayoutId::Wide, display, &windows, &options)
                    })
                    .expect("padded wide layout computation should succeed");

                    let master = &placements[0];
                    let expected_stack_y =
                        master.frame.y() + master.frame.height() as i32 + p as i32;

                    for secondary in &placements[1..] {
                        assert_eq!(
                            secondary.frame.y(),
                            expected_stack_y,
                            "secondary stack.y must equal master.y + master.height + P in Wide (P: {}, display: {:?}, ratio: {})",
                            p,
                            display,
                            ratio
                        );
                    }
                }
            }
        }
    }
}

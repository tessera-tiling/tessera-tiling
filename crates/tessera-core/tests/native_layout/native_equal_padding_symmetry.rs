// SPDX-License-Identifier: GPL-3.0-or-later
//! Uniform inner padding: gaps between adjacent slots, borders, and outer margins.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, WindowId, WindowTile,
    compute_layout_with_margins,
};

use crate::native_layout::rects::{RectEdges, rect};

fn tiles(count: u64) -> Vec<WindowTile> {
    (1..=count)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect()
}

fn options_with_margins(margins: Insets) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins,
    }
}

fn zero_margin_options() -> LayoutOptions {
    options_with_margins(Insets::default())
}

fn frame_padding(size: u32) -> WindowFrameMargins {
    WindowFrameMargins {
        enabled: true,
        smart: false,
        size,
    }
}

// ---------------------------------------------------------------------------
// (1) Distance between master column right edge and stack column left edge equals P
// ---------------------------------------------------------------------------

#[test]
fn master_column_right_edge_and_stack_column_left_edge_distance_equals_padding() {
    let screens = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1440, 900),
        rect(0, 0, 1200, 800),
    ];
    let paddings = [0, 4, 7, 10, 15, 20, 32];
    let layouts_master_left = [LayoutId::Tall, LayoutId::TwoPane, LayoutId::WidescreenTall];

    for screen in screens {
        for &p in &paddings {
            for layout in layouts_master_left {
                for window_count in 2..=5 {
                    let windows = tiles(window_count);
                    let placements = compute_layout_with_margins(LayoutRequest {
                        frame_margins: frame_padding(p),
                        global_visible_window_count: windows.len(),
                        ..LayoutRequest::new(layout, screen, &windows, &zero_margin_options())
                    })
                    .unwrap_or_else(|e| {
                        panic!("layout {layout:?} with {window_count} windows, P={p} failed: {e:?}")
                    });

                    let master = &placements[0];
                    let master_right = master.frame.right();

                    // Every stack window must align at the same left edge, exactly P away from master right
                    for stack_window in &placements[1..] {
                        let stack_left = stack_window.frame.x();
                        let horizontal_gap = stack_left - master_right;

                        assert_eq!(
                            horizontal_gap, p as i32,
                            "distance between master right ({master_right}) and stack left ({stack_left}) \
                             must equal P={p} for layout {layout:?} with {window_count} windows on screen {screen:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn tall_right_layout_distance_between_stack_right_and_master_left_equals_padding() {
    let screens = [rect(0, 0, 1920, 1080), rect(50, 50, 1280, 800)];
    let paddings = [0, 5, 8, 12, 17, 24];

    for screen in screens {
        for &p in &paddings {
            for window_count in 2..=5 {
                let windows = tiles(window_count);
                let placements = compute_layout_with_margins(LayoutRequest {
                    frame_margins: frame_padding(p),
                    global_visible_window_count: windows.len(),
                    ..LayoutRequest::new(
                        LayoutId::TallRight,
                        screen,
                        &windows,
                        &zero_margin_options(),
                    )
                })
                .unwrap_or_else(|e| {
                    panic!("TallRight with {window_count} windows, P={p} failed: {e:?}")
                });

                // In TallRight, master is at index 0 (right column), stack windows are at indices 1..
                let master = &placements[0];
                let master_left = master.frame.x();

                for stack_window in &placements[1..] {
                    let stack_right = stack_window.frame.right();
                    let horizontal_gap = master_left - stack_right;

                    assert_eq!(
                        horizontal_gap, p as i32,
                        "TallRight gap between stack right ({stack_right}) and master left ({master_left}) \
                         must equal P={p} with {window_count} windows on screen {screen:?}"
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// (2) Vertical distance between adjacent stack window slots equals P
// ---------------------------------------------------------------------------

#[test]
fn vertical_distance_between_adjacent_stack_window_slots_equals_padding() {
    let screens = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1440, 900),
        rect(0, 0, 1200, 800),
    ];
    let paddings = [0, 3, 6, 9, 14, 21, 30];
    let layouts_with_stack = [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::WidescreenTall,
        LayoutId::WidescreenTallRight,
    ];

    for screen in screens {
        for &p in &paddings {
            for layout in layouts_with_stack {
                // At least 2 stack windows required (total >= 3 windows with 1 master)
                for window_count in 3..=6 {
                    let windows = tiles(window_count);
                    let placements = compute_layout_with_margins(LayoutRequest {
                        frame_margins: frame_padding(p),
                        global_visible_window_count: windows.len(),
                        ..LayoutRequest::new(layout, screen, &windows, &zero_margin_options())
                    })
                    .unwrap_or_else(|e| {
                        panic!("layout {layout:?} with {window_count} windows, P={p} failed: {e:?}")
                    });

                    let mut stack_windows = placements[1..].to_vec();
                    stack_windows.sort_by_key(|w| w.frame.y());
                    for pair in stack_windows.windows(2) {
                        let top = &pair[0];
                        let bottom = &pair[1];
                        let vertical_gap = bottom.frame.y() - top.frame.bottom();

                        assert_eq!(
                            vertical_gap, p as i32,
                            "vertical distance between adjacent stack slots must equal P={p} \
                             for layout {layout:?} with {window_count} windows on screen {screen:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn row_layout_vertical_distance_between_adjacent_slots_equals_padding() {
    let screen = rect(0, 0, 1600, 1200);
    let paddings = [0, 4, 8, 11, 16, 25];

    for &p in &paddings {
        for window_count in 2..=5 {
            let windows = tiles(window_count);
            let placements = compute_layout_with_margins(LayoutRequest {
                frame_margins: frame_padding(p),
                global_visible_window_count: windows.len(),
                ..LayoutRequest::new(LayoutId::Row, screen, &windows, &zero_margin_options())
            })
            .unwrap_or_else(|e| panic!("Row with {window_count} windows, P={p} failed: {e:?}"));

            for pair in placements.windows(2) {
                let vertical_gap = pair[1].frame.y() - pair[0].frame.bottom();
                assert_eq!(
                    vertical_gap, p as i32,
                    "Row adjacent vertical gap must equal P={p} with {window_count} windows"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// (3) Padding is applied uniformly across all adjacent window borders
// ---------------------------------------------------------------------------

#[test]
fn padding_is_applied_uniformly_across_horizontal_and_vertical_borders_in_tall() {
    let screen = rect(0, 0, 1920, 1080);
    let paddings = [0, 6, 10, 15, 22];

    for &p in &paddings {
        // 1 master + 2 stack windows: both horizontal (master-stack) and vertical (stack-stack) borders exist
        let windows = tiles(3);
        let placements = compute_layout_with_margins(LayoutRequest {
            frame_margins: frame_padding(p),
            global_visible_window_count: windows.len(),
            ..LayoutRequest::new(LayoutId::Tall, screen, &windows, &zero_margin_options())
        })
        .expect("Tall layout 3 windows should succeed");

        let master = &placements[0];
        let stack1 = &placements[1];
        let stack2 = &placements[2];

        let horizontal_gap = stack1.frame.x() - master.frame.right();
        let vertical_gap = stack2.frame.y() - stack1.frame.bottom();

        assert_eq!(
            horizontal_gap, p as i32,
            "horizontal border gap must equal P={p}"
        );
        assert_eq!(
            vertical_gap, p as i32,
            "vertical border gap must equal P={p}"
        );
        assert_eq!(
            horizontal_gap, vertical_gap,
            "padding must be uniform across horizontal and vertical borders (P={p})"
        );
    }
}

#[test]
fn padding_is_applied_uniformly_across_all_grid_borders() {
    let screen = rect(0, 0, 1600, 1200);
    let paddings = [0, 5, 8, 12, 18, 26];

    for &p in &paddings {
        // 4 windows in Grid -> 2x2 grid:
        // [0] top-left, [1] bottom-left, [2] top-right, [3] bottom-right
        let windows = tiles(4);
        let placements = compute_layout_with_margins(LayoutRequest {
            frame_margins: frame_padding(p),
            global_visible_window_count: windows.len(),
            ..LayoutRequest::new(LayoutId::Grid, screen, &windows, &zero_margin_options())
        })
        .expect("Grid layout 4 windows should succeed");

        let tl = &placements[0];
        let bl = &placements[1];
        let tr = &placements[2];
        let br = &placements[3];

        let top_horizontal_gap = tr.frame.x() - tl.frame.right();
        let bottom_horizontal_gap = br.frame.x() - bl.frame.right();
        let left_vertical_gap = bl.frame.y() - tl.frame.bottom();
        let right_vertical_gap = br.frame.y() - tr.frame.bottom();

        assert_eq!(top_horizontal_gap, p as i32);
        assert_eq!(bottom_horizontal_gap, p as i32);
        assert_eq!(left_vertical_gap, p as i32);
        assert_eq!(right_vertical_gap, p as i32);

        // Uniform across all 4 internal borders
        assert_eq!(top_horizontal_gap, bottom_horizontal_gap);
        assert_eq!(left_vertical_gap, right_vertical_gap);
        assert_eq!(top_horizontal_gap, left_vertical_gap);
    }
}

#[test]
fn padding_is_applied_uniformly_across_all_column_borders() {
    let screen = rect(0, 0, 1800, 900);
    let paddings = [0, 4, 9, 14, 20];

    for &p in &paddings {
        for count in 2..=5 {
            let windows = tiles(count);
            let placements = compute_layout_with_margins(LayoutRequest {
                frame_margins: frame_padding(p),
                global_visible_window_count: windows.len(),
                ..LayoutRequest::new(LayoutId::Column, screen, &windows, &zero_margin_options())
            })
            .expect("Column layout should succeed");

            for pair in placements.windows(2) {
                let gap = pair[1].frame.x() - pair[0].frame.right();
                assert_eq!(
                    gap, p as i32,
                    "Column border gap must be uniformly P={p} for {count} windows"
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// (4) Outer borders maintain exact outer margin distances without leaking inner padding
// ---------------------------------------------------------------------------

#[test]
fn outer_borders_maintain_exact_outer_margin_distances_with_zero_padding() {
    let screen = rect(50, 100, 1920, 1080);
    let outer_margins = [
        Insets::default(),
        Insets {
            top: 15,
            right: 25,
            bottom: 35,
            left: 45,
        },
        Insets {
            top: 20,
            right: 20,
            bottom: 20,
            left: 20,
        },
    ];
    let full_span_layouts = [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::Grid,
        LayoutId::Maximized,
    ];

    for outer in outer_margins {
        let opts = options_with_margins(outer);
        for layout in full_span_layouts {
            for count in 1..=5 {
                let windows = tiles(count);
                let placements = compute_layout_with_margins(LayoutRequest {
                    frame_margins: frame_padding(0),
                    global_visible_window_count: windows.len(),
                    ..LayoutRequest::new(layout, screen, &windows, &opts)
                })
                .unwrap_or_else(|e| {
                    panic!(
                        "layout {layout:?} with {count} windows, outer={outer:?}, P=0 failed: {e:?}"
                    )
                });

                let bounds = Rect::bounding_box(placements.iter().map(|p| p.frame)).unwrap();
                let (min_x, min_y) = (bounds.x(), bounds.y());
                let (max_right, max_bottom) = (bounds.right(), bounds.bottom());

                let left_gap = min_x - screen.x();
                let top_gap = min_y - screen.y();
                let right_gap = screen.right() - max_right;
                let bottom_gap = screen.bottom() - max_bottom;

                assert_eq!(
                    left_gap, outer.left as i32,
                    "left outer border must match outer margin exactly (P=0) for {layout:?} with {count} windows"
                );
                assert_eq!(
                    top_gap, outer.top as i32,
                    "top outer border must match outer margin exactly (P=0) for {layout:?} with {count} windows"
                );
                assert_eq!(
                    right_gap, outer.right as i32,
                    "right outer border must match outer margin exactly (P=0) for {layout:?} with {count} windows"
                );
                assert_eq!(
                    bottom_gap, outer.bottom as i32,
                    "bottom outer border must match outer margin exactly (P=0) for {layout:?} with {count} windows"
                );
            }
        }

        // ThreeColumnLeft spans all columns when all 3 columns are populated (count >= 3)
        for count in 3..=5 {
            let windows = tiles(count);
            let placements = compute_layout_with_margins(LayoutRequest {
                frame_margins: frame_padding(0),
                global_visible_window_count: windows.len(),
                ..LayoutRequest::new(LayoutId::ThreeColumnLeft, screen, &windows, &opts)
            })
            .unwrap_or_else(|e| {
                panic!("ThreeColumnLeft with {count} windows, outer={outer:?}, P=0 failed: {e:?}")
            });

            let bounds = Rect::bounding_box(placements.iter().map(|p| p.frame)).unwrap();
            let (min_x, min_y) = (bounds.x(), bounds.y());
            let (max_right, max_bottom) = (bounds.right(), bounds.bottom());

            assert_eq!(min_x - screen.x(), outer.left as i32);
            assert_eq!(min_y - screen.y(), outer.top as i32);
            assert_eq!(screen.right() - max_right, outer.right as i32);
            assert_eq!(screen.bottom() - max_bottom, outer.bottom as i32);
        }
    }
}

#[test]
fn outer_margin_distances_are_invariant_to_inner_stack_window_count() {
    let screen = rect(0, 0, 1920, 1080);
    let outer = Insets {
        top: 12,
        right: 18,
        bottom: 24,
        left: 30,
    };
    let opts = options_with_margins(outer);
    let paddings = [0, 8, 15, 24];
    let layouts = [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::Grid,
    ];

    for &p in &paddings {
        for layout in layouts {
            // As stack windows increase from 1 to 5, the number of internal splits and internal
            // padding gaps grows, but outer borders must NOT leak or shift with stack count!
            let baseline_placements = compute_layout_with_margins(LayoutRequest {
                frame_margins: frame_padding(p),
                global_visible_window_count: 2,
                ..LayoutRequest::new(layout, screen, &tiles(2), &opts)
            })
            .expect("2-window layout should succeed");

            let baseline_min_x = baseline_placements
                .iter()
                .map(|pl| pl.frame.x())
                .min()
                .unwrap();
            let baseline_min_y = baseline_placements
                .iter()
                .map(|pl| pl.frame.y())
                .min()
                .unwrap();
            let baseline_max_right = baseline_placements
                .iter()
                .map(|pl| pl.frame.right())
                .max()
                .unwrap();
            let baseline_max_bottom = baseline_placements
                .iter()
                .map(|pl| pl.frame.bottom())
                .max()
                .unwrap();

            assert_eq!(baseline_min_x - screen.x(), outer.left as i32 + p as i32);
            assert_eq!(baseline_min_y - screen.y(), outer.top as i32 + p as i32);
            assert_eq!(
                screen.right() - baseline_max_right,
                outer.right as i32 + p as i32
            );
            assert_eq!(
                screen.bottom() - baseline_max_bottom,
                outer.bottom as i32 + p as i32
            );

            for count in 3..=6 {
                let placements = compute_layout_with_margins(LayoutRequest {
                    frame_margins: frame_padding(p),
                    global_visible_window_count: count as usize,
                    ..LayoutRequest::new(layout, screen, &tiles(count), &opts)
                })
                .unwrap_or_else(|e| {
                    panic!("layout {layout:?} with {count} windows, P={p} failed: {e:?}")
                });

                let bounds = Rect::bounding_box(placements.iter().map(|pl| pl.frame)).unwrap();
                let (min_x, min_y) = (bounds.x(), bounds.y());
                let (max_right, max_bottom) = (bounds.right(), bounds.bottom());

                assert_eq!(
                    min_x, baseline_min_x,
                    "min_x shifted when adding windows to {layout:?} with P={p}! Inner padding leaked to outer border."
                );
                assert_eq!(
                    min_y, baseline_min_y,
                    "min_y shifted when adding windows to {layout:?} with P={p}! Inner padding leaked to outer border."
                );
                assert_eq!(
                    max_right, baseline_max_right,
                    "max_right shifted when adding windows to {layout:?} with P={p}! Inner padding leaked to outer border."
                );
                assert_eq!(
                    max_bottom, baseline_max_bottom,
                    "max_bottom shifted when adding windows to {layout:?} with P={p}! Inner padding leaked to outer border."
                );
            }
        }
    }
}

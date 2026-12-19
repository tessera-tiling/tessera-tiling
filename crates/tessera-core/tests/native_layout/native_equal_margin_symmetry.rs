// SPDX-License-Identifier: GPL-3.0-or-later
//! Uniform outer margins: screen-edge distances and perimeter symmetry.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use crate::native_layout::rects::{RectEdges, rect};

fn tiles(count: u64) -> Vec<WindowTile> {
    (1..=count)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect()
}

fn uniform_margin_options(m: u32) -> LayoutOptions {
    LayoutOptions {
        margins: Insets {
            top: m,
            right: m,
            bottom: m,
            left: m,
        },
        ..LayoutOptions::default()
    }
}

const FULL_SPAN_LAYOUTS: &[LayoutId] = &[
    LayoutId::Tall,
    LayoutId::Wide,
    LayoutId::TwoPane,
    LayoutId::Column,
    LayoutId::Grid,
    LayoutId::Maximized,
];

#[test]
fn uniform_margin_distance_between_screen_left_edge_and_master_window_left_edge_equals_m() {
    let screens = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1440, 900),
        rect(1920, 0, 2560, 1440),
    ];
    let margins = [5, 10, 16, 25, 40];
    let layouts_with_left_master = [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::ThreeColumnLeft,
        LayoutId::Column,
        LayoutId::Maximized,
    ];

    for screen in screens {
        for &m in &margins {
            let options = uniform_margin_options(m);
            for layout in layouts_with_left_master {
                for window_count in 1..=5 {
                    let windows = tiles(window_count);
                    let placements = compute_layout(layout, screen, &windows, &options)
                        .unwrap_or_else(|e| {
                            panic!("layout {layout:?} with {window_count} windows failed: {e:?}")
                        });

                    let master = &placements[0];
                    let left_distance = master.frame.x() - screen.x();

                    assert_eq!(
                        left_distance, m as i32,
                        "distance between screen left edge and master window left edge must equal M={m} \
                         for layout {layout:?} with {window_count} windows on screen {screen:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn uniform_margin_distance_between_screen_top_edge_and_window_top_edge_equals_m() {
    let screens = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1440, 900),
        rect(1920, 0, 2560, 1440),
    ];
    let margins = [5, 10, 16, 25, 40];

    for screen in screens {
        for &m in &margins {
            let options = uniform_margin_options(m);
            for &layout in FULL_SPAN_LAYOUTS {
                for window_count in 1..=5 {
                    let windows = tiles(window_count);
                    let placements = compute_layout(layout, screen, &windows, &options)
                        .unwrap_or_else(|e| {
                            panic!("layout {layout:?} with {window_count} windows failed: {e:?}")
                        });

                    let topmost = placements
                        .iter()
                        .min_by_key(|p| p.frame.y())
                        .expect("placements must not be empty");
                    let top_distance = topmost.frame.y() - screen.y();

                    assert_eq!(
                        top_distance, m as i32,
                        "distance between screen top edge and topmost window top edge must equal M={m} \
                         for layout {layout:?} with {window_count} windows on screen {screen:?}"
                    );

                    // For layouts where master starts at the top, verify master top edge directly
                    if matches!(
                        layout,
                        LayoutId::Tall | LayoutId::Wide | LayoutId::TwoPane | LayoutId::Maximized
                    ) {
                        let master = &placements[0];
                        let master_top_distance = master.frame.y() - screen.y();
                        assert_eq!(
                            master_top_distance, m as i32,
                            "distance between screen top edge and master window top edge must equal M={m} \
                             for layout {layout:?} with {window_count} windows on screen {screen:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn uniform_margin_distance_between_screen_right_edge_and_window_right_edge_equals_m() {
    let screens = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1440, 900),
        rect(1920, 0, 2560, 1440),
    ];
    let margins = [5, 10, 16, 25, 40];

    for screen in screens {
        for &m in &margins {
            let options = uniform_margin_options(m);
            for &layout in FULL_SPAN_LAYOUTS {
                for window_count in 1..=5 {
                    let windows = tiles(window_count);
                    let placements = compute_layout(layout, screen, &windows, &options)
                        .unwrap_or_else(|e| {
                            panic!("layout {layout:?} with {window_count} windows failed: {e:?}")
                        });

                    let rightmost = placements
                        .iter()
                        .max_by_key(|p| p.frame.right())
                        .expect("placements must not be empty");
                    let right_distance = screen.right() - rightmost.frame.right();

                    assert_eq!(
                        right_distance, m as i32,
                        "distance between screen right edge and rightmost window right edge must equal M={m} \
                         for layout {layout:?} with {window_count} windows on screen {screen:?}"
                    );

                    // For single window, master is the rightmost window
                    if window_count == 1 {
                        let master = &placements[0];
                        let master_right_distance = screen.right() - master.frame.right();
                        assert_eq!(
                            master_right_distance, m as i32,
                            "distance between screen right edge and single master window right edge must equal M={m} \
                             for layout {layout:?} on screen {screen:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn uniform_margin_distance_between_screen_bottom_edge_and_window_bottom_edge_equals_m() {
    let screens = [
        rect(0, 0, 1920, 1080),
        rect(100, 200, 1440, 900),
        rect(1920, 0, 2560, 1440),
    ];
    let margins = [5, 10, 16, 25, 40];

    for screen in screens {
        for &m in &margins {
            let options = uniform_margin_options(m);
            for &layout in FULL_SPAN_LAYOUTS {
                for window_count in 1..=5 {
                    let windows = tiles(window_count);
                    let placements = compute_layout(layout, screen, &windows, &options)
                        .unwrap_or_else(|e| {
                            panic!("layout {layout:?} with {window_count} windows failed: {e:?}")
                        });

                    let bottommost = placements
                        .iter()
                        .max_by_key(|p| p.frame.bottom())
                        .expect("placements must not be empty");
                    let bottom_distance = screen.bottom() - bottommost.frame.bottom();

                    assert_eq!(
                        bottom_distance, m as i32,
                        "distance between screen bottom edge and bottommost window bottom edge must equal M={m} \
                         for layout {layout:?} with {window_count} windows on screen {screen:?}"
                    );

                    // For single window, master is the bottommost window
                    if window_count == 1 {
                        let master = &placements[0];
                        let master_bottom_distance = screen.bottom() - master.frame.bottom();
                        assert_eq!(
                            master_bottom_distance, m as i32,
                            "distance between screen bottom edge and single master window bottom edge must equal M={m} \
                             for layout {layout:?} on screen {screen:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn uniform_margin_single_master_window_perimeter_symmetry_all_four_edges_equal_m() {
    let screens = [
        rect(0, 0, 1920, 1080),
        rect(50, 75, 1280, 800),
        rect(1920, 1080, 2560, 1440),
    ];
    let margins = [1, 8, 15, 32, 60];
    let layouts = [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::TwoPaneRight,
        LayoutId::ThreeColumnLeft,
        LayoutId::MiddleWide,
        LayoutId::ThreeColumnRight,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::Maximized,
        LayoutId::Grid,
    ];

    for screen in screens {
        for &m in &margins {
            let options = uniform_margin_options(m);
            for layout in layouts {
                let windows = tiles(1);
                let placements = compute_layout(layout, screen, &windows, &options)
                    .unwrap_or_else(|e| panic!("single window layout {layout:?} failed: {e:?}"));

                let master = placements[0].frame;
                let d_left = master.x() - screen.x();
                let d_top = master.y() - screen.y();
                let d_right = screen.right() - master.right();
                let d_bottom = screen.bottom() - master.bottom();

                assert_eq!(
                    d_left, m as i32,
                    "left distance must be M={m} for layout {layout:?} on screen {screen:?}"
                );
                assert_eq!(
                    d_top, m as i32,
                    "top distance must be M={m} for layout {layout:?} on screen {screen:?}"
                );
                assert_eq!(
                    d_right, m as i32,
                    "right distance must be M={m} for layout {layout:?} on screen {screen:?}"
                );
                assert_eq!(
                    d_bottom, m as i32,
                    "bottom distance must be M={m} for layout {layout:?} on screen {screen:?}"
                );

                // Check 4-way equality: all perimeter margins are mutually equal
                assert_eq!(
                    d_left, d_right,
                    "horizontal symmetry violated for layout {layout:?}"
                );
                assert_eq!(
                    d_top, d_bottom,
                    "vertical symmetry violated for layout {layout:?}"
                );
                assert_eq!(
                    d_left, d_top,
                    "orthogonal perimeter symmetry violated for layout {layout:?}"
                );
            }
        }
    }
}

#[test]
fn uniform_margin_multi_window_perimeter_symmetry() {
    let screens = [rect(0, 0, 1920, 1080), rect(120, 80, 1600, 900)];
    let margins = [10, 20, 30];

    for screen in screens {
        for &m in &margins {
            let options = uniform_margin_options(m);
            for &layout in FULL_SPAN_LAYOUTS {
                for count in 2..=6 {
                    let windows = tiles(count);
                    let placements = compute_layout(layout, screen, &windows, &options)
                        .unwrap_or_else(|e| {
                            panic!("layout {layout:?} with {count} windows failed: {e:?}")
                        });

                    let bounds = Rect::bounding_box(placements.iter().map(|p| p.frame)).unwrap();
                    let (min_x, min_y) = (bounds.x(), bounds.y());
                    let (max_right, max_bottom) = (bounds.right(), bounds.bottom());

                    let d_left = min_x - screen.x();
                    let d_top = min_y - screen.y();
                    let d_right = screen.right() - max_right;
                    let d_bottom = screen.bottom() - max_bottom;

                    assert_eq!(
                        d_left, m as i32,
                        "left outer perimeter margin must be M={m} for layout {layout:?} with {count} windows"
                    );
                    assert_eq!(
                        d_top, m as i32,
                        "top outer perimeter margin must be M={m} for layout {layout:?} with {count} windows"
                    );
                    assert_eq!(
                        d_right, m as i32,
                        "right outer perimeter margin must be M={m} for layout {layout:?} with {count} windows"
                    );
                    assert_eq!(
                        d_bottom, m as i32,
                        "bottom outer perimeter margin must be M={m} for layout {layout:?} with {count} windows"
                    );
                }
            }
        }
    }
}

#[test]
fn uniform_margin_three_column_perimeter_symmetry_when_fully_occupied() {
    let screens = [rect(0, 0, 1920, 1080), rect(50, 50, 1440, 900)];
    let margins = [8, 16, 24];
    let layouts = [
        LayoutId::ThreeColumnLeft,
        LayoutId::MiddleWide,
        LayoutId::ThreeColumnRight,
    ];

    for screen in screens {
        for &m in &margins {
            let options = uniform_margin_options(m);
            for layout in layouts {
                // When 3 or more windows occupy all three columns:
                for count in 3..=6 {
                    let windows = tiles(count);
                    let placements = compute_layout(layout, screen, &windows, &options)
                        .unwrap_or_else(|e| {
                            panic!("layout {layout:?} with {count} windows failed: {e:?}")
                        });

                    let bounds = Rect::bounding_box(placements.iter().map(|p| p.frame)).unwrap();
                    let (min_x, min_y) = (bounds.x(), bounds.y());
                    let (max_right, max_bottom) = (bounds.right(), bounds.bottom());

                    assert_eq!(min_x - screen.x(), m as i32);
                    assert_eq!(min_y - screen.y(), m as i32);
                    assert_eq!(screen.right() - max_right, m as i32);
                    assert_eq!(screen.bottom() - max_bottom, m as i32);
                }
            }
        }
    }
}

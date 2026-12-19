// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, compute_layout,
    compute_layout_with_margins,
};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn zero_options() -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    }
}

fn frame_padding(size: u32) -> WindowFrameMargins {
    WindowFrameMargins {
        enabled: true,
        smart: false,
        size,
    }
}

// ---------------------------------------------------------------------------
// (1) Setting inner padding P=0 produces wider/taller slots than P > 0
// ---------------------------------------------------------------------------

#[test]
fn zero_padding_produces_strictly_wider_and_taller_slots_than_positive_padding_in_tall_layout() {
    let area = rect(0, 0, 1200, 800);
    let window_list = tiles(3);
    let opts = zero_options();

    let zero_p = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(0),
        global_visible_window_count: window_list.len(),
        ..LayoutRequest::new(LayoutId::Tall, area, &window_list, &opts)
    })
    .expect("P=0 tall layout should succeed");

    let padded = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(12),
        global_visible_window_count: window_list.len(),
        ..LayoutRequest::new(LayoutId::Tall, area, &window_list, &opts)
    })
    .expect("P=12 tall layout should succeed");

    assert_eq!(zero_p.len(), padded.len());
    for (z, p) in zero_p.iter().zip(&padded) {
        assert!(
            z.frame.width() > p.frame.width(),
            "slot with P=0 width ({}) must be strictly wider than with P=12 ({})",
            z.frame.width(),
            p.frame.width()
        );
        assert!(
            z.frame.height() > p.frame.height(),
            "slot with P=0 height ({}) must be strictly taller than with P=12 ({})",
            z.frame.height(),
            p.frame.height()
        );
    }
}

#[test]
fn zero_padding_produces_wider_or_taller_slots_across_all_tiling_layouts() {
    let area = rect(0, 0, 1280, 800);
    let window_list = tiles(4);
    let opts = zero_options();

    let layouts = [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::TwoPaneRight,
        LayoutId::ThreeColumnLeft,
        LayoutId::MiddleWide,
        LayoutId::ThreeColumnRight,
        LayoutId::FourColumnLeft,
        LayoutId::FourColumnRight,
        LayoutId::Maximized,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::WidescreenTall,
        LayoutId::WidescreenTallRight,
        LayoutId::Bsp,
        LayoutId::Grid,
    ];

    for layout in layouts {
        let zero_p = compute_layout_with_margins(LayoutRequest {
            frame_margins: frame_padding(0),
            global_visible_window_count: window_list.len(),
            ..LayoutRequest::new(layout, area, &window_list, &opts)
        })
        .unwrap_or_else(|e| panic!("layout {:?} with P=0 failed: {:?}", layout, e));

        let padded = compute_layout_with_margins(LayoutRequest {
            frame_margins: frame_padding(10),
            global_visible_window_count: window_list.len(),
            ..LayoutRequest::new(layout, area, &window_list, &opts)
        })
        .unwrap_or_else(|e| panic!("layout {:?} with P=10 failed: {:?}", layout, e));

        assert_eq!(zero_p.len(), padded.len());
        for (idx, (z, p)) in zero_p.iter().zip(&padded).enumerate() {
            assert!(
                z.frame.width() >= p.frame.width(),
                "layout {:?} window {} with P=0 width ({}) < P=10 width ({})",
                layout,
                idx,
                z.frame.width(),
                p.frame.width()
            );
            assert!(
                z.frame.height() >= p.frame.height(),
                "layout {:?} window {} with P=0 height ({}) < P=10 height ({})",
                layout,
                idx,
                z.frame.height(),
                p.frame.height()
            );
            assert!(
                z.frame.width() > p.frame.width() || z.frame.height() > p.frame.height(),
                "layout {:?} window {} must be strictly larger in at least one dimension",
                layout,
                idx
            );
        }
    }
}

#[test]
fn zero_padding_maximizes_single_window_to_full_work_area() {
    let area = rect(50, 100, 1920, 1080);
    let window_list = tiles(1);
    let opts = zero_options();

    let placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(0),
        global_visible_window_count: 1,
        ..LayoutRequest::new(LayoutId::Tall, area, &window_list, &opts)
    })
    .expect("single window layout should succeed");

    assert_eq!(placements.len(), 1);
    assert_eq!(placements[0].frame, area);
    assert_eq!(placements[0].frame.width(), area.width());
    assert_eq!(placements[0].frame.height(), area.height());
}

// ---------------------------------------------------------------------------
// (2) Slot area strictly decreases as padding P increases
// ---------------------------------------------------------------------------

#[test]
fn slot_area_strictly_decreases_as_inner_padding_increases() {
    let area = rect(0, 0, 1600, 1200);
    let window_list = tiles(3);
    let opts = zero_options();

    let padding_steps: [u32; 5] = [0, 4, 8, 14, 20];
    let layouts = [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::Grid,
        LayoutId::TwoPane,
        LayoutId::ThreeColumnLeft,
    ];

    for layout in layouts {
        let results_by_p: Vec<Vec<Rect>> = padding_steps
            .iter()
            .map(|&p| {
                let placements = compute_layout_with_margins(LayoutRequest {
                    frame_margins: frame_padding(p),
                    global_visible_window_count: window_list.len(),
                    ..LayoutRequest::new(layout, area, &window_list, &opts)
                })
                .unwrap_or_else(|e| panic!("layout {:?} with P={} failed: {:?}", layout, p, e));
                placements.into_iter().map(|pl| pl.frame).collect()
            })
            .collect();

        // Total area strictly decreases
        let total_areas: Vec<u64> = results_by_p
            .iter()
            .map(|frames| {
                frames
                    .iter()
                    .map(|f| f.width() as u64 * f.height() as u64)
                    .sum::<u64>()
            })
            .collect();

        for i in 0..total_areas.len() - 1 {
            assert!(
                total_areas[i] > total_areas[i + 1],
                "layout {:?}: total area with P={} ({}) must be strictly greater than with P={} ({})",
                layout,
                padding_steps[i],
                total_areas[i],
                padding_steps[i + 1],
                total_areas[i + 1]
            );
        }

        // Each individual slot area strictly decreases
        for slot_idx in 0..window_list.len() {
            let slot_areas: Vec<u64> = results_by_p
                .iter()
                .map(|frames| frames[slot_idx].width() as u64 * frames[slot_idx].height() as u64)
                .collect();

            for i in 0..slot_areas.len() - 1 {
                assert!(
                    slot_areas[i] > slot_areas[i + 1],
                    "layout {:?} slot {}: area with P={} ({}) must be strictly greater than with P={} ({})",
                    layout,
                    slot_idx,
                    padding_steps[i],
                    slot_areas[i],
                    padding_steps[i + 1],
                    slot_areas[i + 1]
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// (3) With P=0, adjacent slot edges share identical coordinate points
// ---------------------------------------------------------------------------

#[test]
fn zero_padding_shares_identical_coordinate_boundaries_between_horizontal_slots() {
    let area = rect(100, 200, 1200, 800);
    let window_list = tiles(4);
    let opts = zero_options();

    let placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(0),
        global_visible_window_count: window_list.len(),
        ..LayoutRequest::new(LayoutId::Column, area, &window_list, &opts)
    })
    .expect("column layout should succeed");

    assert_eq!(placements.first().unwrap().frame.x(), area.x());
    for pair in placements.windows(2) {
        let left = pair[0].frame;
        let right = pair[1].frame;

        assert_eq!(
            left.x() + left.width() as i32,
            right.x(),
            "horizontal boundary must be identical coordinate point without gap or overlap"
        );
        assert_eq!(left.y(), area.y());
        assert_eq!(right.y(), area.y());
        assert_eq!(left.height(), area.height());
        assert_eq!(right.height(), area.height());
    }
    let last = placements.last().unwrap().frame;
    assert_eq!(
        last.x() + last.width() as i32,
        area.x() + area.width() as i32
    );
}

#[test]
fn zero_padding_shares_identical_coordinate_boundaries_between_vertical_slots() {
    let area = rect(50, 60, 900, 1200);
    let window_list = tiles(4);
    let opts = zero_options();

    let placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(0),
        global_visible_window_count: window_list.len(),
        ..LayoutRequest::new(LayoutId::Row, area, &window_list, &opts)
    })
    .expect("row layout should succeed");

    assert_eq!(placements.first().unwrap().frame.y(), area.y());
    for pair in placements.windows(2) {
        let top = pair[0].frame;
        let bottom = pair[1].frame;

        assert_eq!(
            top.y() + top.height() as i32,
            bottom.y(),
            "vertical boundary must be identical coordinate point without gap or overlap"
        );
        assert_eq!(top.x(), area.x());
        assert_eq!(bottom.x(), area.x());
        assert_eq!(top.width(), area.width());
        assert_eq!(bottom.width(), area.width());
    }
    let last = placements.last().unwrap().frame;
    assert_eq!(
        last.y() + last.height() as i32,
        area.y() + area.height() as i32
    );
}

#[test]
fn zero_padding_shares_exact_coordinates_between_master_and_stack_panes() {
    let area = rect(0, 0, 1000, 600);
    let window_list = tiles(3);
    let opts = zero_options();

    let placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(0),
        global_visible_window_count: window_list.len(),
        ..LayoutRequest::new(LayoutId::Tall, area, &window_list, &opts)
    })
    .expect("tall layout should succeed");

    let master = placements[0].frame;
    let stack1 = placements[1].frame;
    let stack2 = placements[2].frame;

    // Master right edge exactly meets stack left edge
    assert_eq!(master.x() + master.width() as i32, stack1.x());
    assert_eq!(master.x() + master.width() as i32, stack2.x());

    // Stack1 bottom edge exactly meets stack2 top edge
    assert_eq!(stack1.y() + stack1.height() as i32, stack2.y());

    // Outer boundaries match area
    assert_eq!(master.x(), area.x());
    assert_eq!(master.y(), area.y());
    assert_eq!(master.height(), area.height());
    assert_eq!(
        stack1.x() + stack1.width() as i32,
        area.x() + area.width() as i32
    );
    assert_eq!(
        stack2.y() + stack2.height() as i32,
        area.y() + area.height() as i32
    );
}

#[test]
fn zero_padding_grid_adjacent_edges_match_exactly_in_x_and_y() {
    let area = rect(10, 20, 800, 600);
    let window_list = tiles(4);
    let opts = zero_options();

    let placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(0),
        global_visible_window_count: window_list.len(),
        ..LayoutRequest::new(LayoutId::Grid, area, &window_list, &opts)
    })
    .expect("grid layout should succeed");

    let tl = placements[0].frame;
    let bl = placements[1].frame;
    let tr = placements[2].frame;
    let br = placements[3].frame;

    // Horizontal edges between columns
    assert_eq!(tl.x() + tl.width() as i32, tr.x());
    assert_eq!(bl.x() + bl.width() as i32, br.x());

    // Vertical edges between rows
    assert_eq!(tl.y() + tl.height() as i32, bl.y());
    assert_eq!(tr.y() + tr.height() as i32, br.y());

    // Outer bounds
    assert_eq!(tl.x(), area.x());
    assert_eq!(tl.y(), area.y());
    assert_eq!(tr.x() + tr.width() as i32, area.x() + area.width() as i32);
    assert_eq!(br.y() + br.height() as i32, area.y() + area.height() as i32);
}

// ---------------------------------------------------------------------------
// (4) Zero-padding calculations execute without division-by-zero or remainder errors
// ---------------------------------------------------------------------------

#[test]
fn zero_padding_handles_odd_and_prime_screen_dimensions_without_remainder_errors() {
    let odd_screens = [
        rect(0, 0, 901, 701),
        rect(13, 27, 1367, 769),
        rect(-100, 50, 1923, 1081),
        rect(0, 0, 101, 101),
        rect(5, 5, 37, 37),
    ];

    let counts = [1, 2, 3, 5, 7, 11];
    let opts = zero_options();

    for area in odd_screens {
        for count in counts {
            let window_list = tiles(count);

            // Test Column: exact coverage across odd widths without remainder loss
            let col_placements = compute_layout_with_margins(LayoutRequest {
                frame_margins: frame_padding(0),
                global_visible_window_count: window_list.len(),
                ..LayoutRequest::new(LayoutId::Column, area, &window_list, &opts)
            })
            .expect("column layout with P=0 must succeed on odd dimension");

            let sum_w: u32 = col_placements.iter().map(|p| p.frame.width()).sum();
            assert_eq!(
                sum_w,
                area.width(),
                "cumulative width must equal area width exactly on odd dimensions (no lost remainder pixels)"
            );

            // Test Row: exact coverage across odd heights without remainder loss
            let row_placements = compute_layout_with_margins(LayoutRequest {
                frame_margins: frame_padding(0),
                global_visible_window_count: window_list.len(),
                ..LayoutRequest::new(LayoutId::Row, area, &window_list, &opts)
            })
            .expect("row layout with P=0 must succeed on odd dimension");

            let sum_h: u32 = row_placements.iter().map(|p| p.frame.height()).sum();
            assert_eq!(
                sum_h,
                area.height(),
                "cumulative height must equal area height exactly on odd dimensions (no lost remainder pixels)"
            );
        }
    }
}

#[test]
fn zero_padding_handles_zero_and_single_window_without_division_by_zero() {
    let area = rect(0, 0, 1920, 1080);
    let opts = zero_options();

    // 0 windows: returns empty Ok without division by zero
    let empty_res = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(0),
        global_visible_window_count: 0,
        ..LayoutRequest::new(LayoutId::Tall, area, &[], &opts)
    })
    .expect("zero windows must produce empty placement vector");
    assert!(empty_res.is_empty());

    // 1 window: returns single slot covering full area
    let single_res = compute_layout_with_margins(LayoutRequest {
        frame_margins: frame_padding(0),
        global_visible_window_count: 1,
        ..LayoutRequest::new(LayoutId::Grid, area, &tiles(1), &opts)
    })
    .expect("single window grid must succeed");
    assert_eq!(single_res.len(), 1);
    assert_eq!(single_res[0].frame, area);
}

#[test]
fn zero_padding_handles_extreme_and_degenerate_dimensions_safely() {
    let degenerate_areas = [
        rect(0, 0, 1, 1),
        rect(0, 0, 2, 2),
        rect(0, 0, 3, 1000),
        rect(0, 0, 1000, 3),
        rect(-5000, -5000, 10, 10),
    ];

    let opts = zero_options();

    for area in degenerate_areas {
        for count in [1, 2, 5] {
            let window_list = tiles(count);
            for layout in [
                LayoutId::Tall,
                LayoutId::Wide,
                LayoutId::Column,
                LayoutId::Row,
                LayoutId::Grid,
            ] {
                // Must either succeed with valid in-bounds placements or return DegenerateGeometry error.
                // It must NEVER panic with division-by-zero or remainder error.
                match compute_layout_with_margins(LayoutRequest {
                    frame_margins: frame_padding(0),
                    global_visible_window_count: window_list.len(),
                    ..LayoutRequest::new(layout, area, &window_list, &opts)
                }) {
                    Ok(placements) => {
                        assert_eq!(placements.len(), window_list.len());
                        for (i, a) in placements.iter().enumerate() {
                            assert_eq!(
                                area.intersection(a.frame),
                                Some(a.frame),
                                "slot outside degenerate area {area:?}: {:?}",
                                a.frame
                            );
                            for b in &placements[i + 1..] {
                                assert!(
                                    a.frame.intersection(b.frame).is_none(),
                                    "degenerate overlap: {:?} and {:?}",
                                    a.frame,
                                    b.frame
                                );
                            }
                        }
                    }
                    Err(err) => {
                        // Acceptable error when geometry cannot fit non-empty windows
                        assert!(
                            matches!(err, tessera_core::layout::LayoutError::DegenerateGeometry),
                            "unexpected error for layout {:?}: {:?}",
                            layout,
                            err
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn zero_padding_executes_safely_across_all_supported_layout_types() {
    let area = rect(0, 0, 1920, 1080);
    let window_list = tiles(3);
    let opts = zero_options();

    for layout in LayoutId::ALL {
        let result = compute_layout_with_margins(LayoutRequest {
            frame_margins: frame_padding(0),
            global_visible_window_count: window_list.len(),
            ..LayoutRequest::new(layout, area, &window_list, &opts)
        });

        assert!(
            result.is_ok(),
            "layout {:?} with P=0 must execute successfully without arithmetic errors, got: {:?}",
            layout,
            result.err()
        );
        let placements = result.unwrap();
        if layout == LayoutId::Floating {
            assert!(placements.is_empty());
        } else {
            assert_eq!(placements.len(), window_list.len());
        }
    }
}

#[test]
fn zero_padding_via_default_compute_layout_matches_explicit_zero_margins() {
    let area = rect(0, 0, 1280, 800);
    let window_list = tiles(3);
    let opts = zero_options();

    for layout in [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::Grid,
    ] {
        let from_default = compute_layout(layout, area, &window_list, &opts)
            .expect("default compute_layout should succeed");

        let from_explicit = compute_layout_with_margins(LayoutRequest {
            frame_margins: frame_padding(0),
            global_visible_window_count: window_list.len(),
            ..LayoutRequest::new(layout, area, &window_list, &opts)
        })
        .expect("explicit zero margins should succeed");

        assert_eq!(
            from_default, from_explicit,
            "default compute_layout must equal explicit P=0 frame margins for {:?}",
            layout
        );
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect, translate_frame};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins,
    WindowMinimumSize, compute_layout, compute_layout_with_floors, compute_layout_with_margins,
};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn default_options() -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    }
}

fn assert_contained(area: Rect, placement: &Placement) {
    let frame = placement.frame;
    assert!(
        frame.x() >= area.x(),
        "frame x ({}) must be >= area x ({})",
        frame.x(),
        area.x()
    );
    assert!(
        frame.y() >= area.y(),
        "frame y ({}) must be >= area y ({})",
        frame.y(),
        area.y()
    );
    assert!(
        i64::from(frame.x()) + i64::from(frame.width())
            <= i64::from(area.x()) + i64::from(area.width()),
        "frame right ({}) must be <= area right ({})",
        frame.x() as i64 + frame.width() as i64,
        area.x() as i64 + area.width() as i64
    );
    assert!(
        i64::from(frame.y()) + i64::from(frame.height())
            <= i64::from(area.y()) + i64::from(area.height()),
        "frame bottom ({}) must be <= area bottom ({})",
        frame.y() as i64 + frame.height() as i64,
        area.y() as i64 + area.height() as i64
    );
}

fn assert_non_overlapping(placements: &[Placement]) {
    for i in 0..placements.len() {
        for j in (i + 1)..placements.len() {
            let intersection = placements[i].frame.intersection(placements[j].frame);
            assert_eq!(
                intersection,
                None,
                "placements {} and {} overlap at {:?}",
                placements[i].window.raw(),
                placements[j].window.raw(),
                intersection
            );
        }
    }
}

// ============================================================================
// Group 1: Multi-head display coordinate mapping with non-zero origins
// ============================================================================

#[test]
fn multi_head_coordinate_mapping_with_negative_and_nonzero_origins() {
    let head_primary = rect(0, 0, 1920, 1080);
    let head_right = rect(1920, 0, 2560, 1440);
    let head_left_negative_x = rect(-1920, 0, 1920, 1080);
    let head_above_negative_y = rect(0, -1440, 2560, 1440);
    let head_topleft_negative_both = rect(-2560, -1440, 2560, 1440);
    let head_below_offset = rect(0, 1080, 1920, 1080);

    let heads = [
        head_primary,
        head_right,
        head_left_negative_x,
        head_above_negative_y,
        head_topleft_negative_both,
        head_below_offset,
    ];

    for (i, head_a) in heads.iter().enumerate() {
        for (j, head_b) in heads.iter().enumerate() {
            if i != j {
                assert_eq!(
                    head_a.intersection(*head_b),
                    None,
                    "heads {} and {} should be disjoint",
                    i,
                    j
                );
            }
        }
    }

    assert_eq!(head_left_negative_x.x(), -1920);
    assert_eq!(head_left_negative_x.y(), 0);
    assert_eq!(head_above_negative_y.x(), 0);
    assert_eq!(head_above_negative_y.y(), -1440);
    assert_eq!(head_topleft_negative_both.x(), -2560);
    assert_eq!(head_topleft_negative_both.y(), -1440);
    assert_eq!(head_below_offset.x(), 0);
    assert_eq!(head_below_offset.y(), 1080);
}

#[test]
fn tiling_inside_negative_and_nonzero_origin_displays() {
    let negative_area = rect(-1920, -1080, 1920, 1080);
    let offset_area = rect(2560, 1440, 1920, 1200);
    let test_areas = [negative_area, offset_area];

    let layouts = [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::Grid,
        LayoutId::TwoPane,
        LayoutId::TwoPaneRight,
        LayoutId::ThreeColumnLeft,
        LayoutId::ThreeColumnRight,
        LayoutId::FourColumnLeft,
        LayoutId::FourColumnRight,
        LayoutId::Maximized,
        LayoutId::WidescreenTall,
        LayoutId::WidescreenTallRight,
    ];

    for area in test_areas {
        for layout in layouts {
            for window_count in [1, 2, 3, 5, 8] {
                let windows = tiles(window_count as u64);
                let placements = compute_layout(layout, area, &windows, &default_options())
                    .expect("layout computation in non-zero origin must succeed");

                assert_eq!(placements.len(), window_count);

                for p in &placements {
                    assert_contained(area, p);
                }

                if layout != LayoutId::Maximized
                    && layout != LayoutId::TwoPane
                    && layout != LayoutId::TwoPaneRight
                {
                    assert_non_overlapping(&placements);
                }
            }
        }
    }
}

#[test]
fn translate_frame_across_multi_head_topologies() {
    let primary = rect(0, 0, 1920, 1080);
    let left_head = rect(-1920, 0, 1920, 1080);
    let top_head = rect(0, -1440, 2560, 1440);
    let topleft_head = rect(-2560, -1440, 2560, 1440);
    let bottom_head = rect(0, 1080, 1920, 1080);

    let sources = [primary, left_head, top_head, topleft_head, bottom_head];

    let window_frame = rect(150, 200, 600, 400);

    let on_left = translate_frame(window_frame, &sources, left_head);
    assert_eq!(on_left, rect(-1920 + 150, 200, 600, 400));

    let on_top = translate_frame(window_frame, &sources, top_head);
    assert_eq!(on_top, rect(150, -1440 + 200, 600, 400));

    let on_topleft = translate_frame(window_frame, &sources, topleft_head);
    assert_eq!(on_topleft, rect(-2560 + 150, -1440 + 200, 600, 400));

    let on_bottom = translate_frame(window_frame, &sources, bottom_head);
    assert_eq!(on_bottom, rect(150, 1080 + 200, 600, 400));

    let roundtrip = translate_frame(on_left, &sources, primary);
    assert_eq!(roundtrip, window_frame);

    let large_window = rect(100, 100, 3000, 2000);
    let clamped_on_left = translate_frame(large_window, &sources, left_head);
    assert_eq!(clamped_on_left, rect(-1920, 0, 1920, 1080));
}

#[test]
fn translate_frame_multi_head_overlap_disambiguation() {
    let head_a = rect(0, 0, 1920, 1080);
    let head_b = rect(1920, 0, 1920, 1080);
    let heads = [head_a, head_b];

    let mostly_on_a = rect(1800, 100, 400, 300);
    assert_eq!(
        mostly_on_a
            .intersection(head_a)
            .map(|r| r.width() * r.height()),
        Some(120 * 300)
    );
    assert_eq!(
        mostly_on_a
            .intersection(head_b)
            .map(|r| r.width() * r.height()),
        Some(280 * 300)
    );

    let target = rect(-1920, -1080, 1920, 1080);
    let translated = translate_frame(mostly_on_a, &heads, target);
    assert_eq!(translated.x(), -1920);
    assert_eq!(translated.y(), -1080 + 100);
    assert_eq!(translated.width(), 400);
    assert_eq!(translated.height(), 300);
}

// ============================================================================
// Group 2: Window frame and margin deductions without rounding drift
// ============================================================================

#[test]
fn cumulative_margin_deductions_zero_drift_across_100_iterations() {
    for iter in 0..100 {
        let width = 1000 + (iter * 7) % 37;
        let height = 800 + (iter * 11) % 31;
        let area = rect(-100, 50, width, height);

        let margin_size = (iter % 25) + 1;
        let margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: margin_size,
        };

        for window_count in [2, 3, 5, 7] {
            let windows = tiles(window_count as u64);

            let placements = compute_layout_with_margins(LayoutRequest {
                frame_margins: margins,
                global_visible_window_count: window_count,
                ..LayoutRequest::new(LayoutId::Column, area, &windows, &default_options())
            })
            .expect("column layout with margins must compute");

            assert_eq!(placements.len(), window_count);

            let first_frame = placements[0].frame;
            let left_outer_gap = first_frame.x() - area.x();
            assert_eq!(
                left_outer_gap as u32, margin_size,
                "iter {}: left outer gap must exactly equal margin size",
                iter
            );

            let last_frame = placements[window_count - 1].frame;
            let right_outer_gap =
                (area.x() + area.width() as i32) - (last_frame.x() + last_frame.width() as i32);
            assert_eq!(
                right_outer_gap as u32, margin_size,
                "iter {}: right outer gap must exactly equal margin size",
                iter
            );

            for w in 0..(window_count - 1) {
                let curr = placements[w].frame;
                let next = placements[w + 1].frame;
                let inner_gap = next.x() - (curr.x() + curr.width() as i32);
                assert_eq!(
                    inner_gap as u32,
                    margin_size,
                    "iter {}: inner gap between window {} and {} must equal margin size",
                    iter,
                    w,
                    w + 1
                );
            }

            let sum_widths: u32 = placements.iter().map(|p| p.frame.width()).sum();
            let total_gap_space = margin_size * 2 + margin_size * (window_count as u32 - 1);
            assert_eq!(
                sum_widths + total_gap_space,
                area.width(),
                "iter {}: total window widths + all gaps must equal area width exactly with 0 drift",
                iter
            );
        }
    }
}

#[test]
fn idempotent_re_allocation_zero_drift_across_100_cycles() {
    let area = rect(-1920, -500, 1920, 1080);
    let windows = tiles(5);
    let options = LayoutOptions {
        main_pane_count: 2,
        main_pane_ratio: 0.55,
        margins: Insets {
            top: 15,
            right: 20,
            bottom: 15,
            left: 20,
        },
    };
    let margins = WindowFrameMargins {
        enabled: true,
        smart: false,
        size: 9,
    };

    let baseline = compute_layout_with_margins(LayoutRequest {
        frame_margins: margins,
        global_visible_window_count: 5,
        ..LayoutRequest::new(LayoutId::Tall, area, &windows, &options)
    })
    .expect("baseline layout must compute");

    for cycle in 1..=100 {
        let current = compute_layout_with_margins(LayoutRequest {
            frame_margins: margins,
            global_visible_window_count: 5,
            ..LayoutRequest::new(LayoutId::Tall, area, &windows, &options)
        })
        .expect("cycle layout must compute");

        assert_eq!(
            current, baseline,
            "cycle {}: re-tiling allocation drifted from baseline",
            cycle
        );
    }
}

#[test]
fn cumulative_split_exact_coverage_across_100_lengths() {
    for iter in 0..100 {
        let length = 100 + iter as u32;
        let area = rect(0, 0, length, 600);

        for count in 1..=12 {
            let windows = tiles(count as u64);
            let placements = compute_layout(LayoutId::Column, area, &windows, &default_options())
                .expect("column layout computation must succeed");

            assert_eq!(placements.len(), count);

            let covered_width: u32 = placements.iter().map(|p| p.frame.width()).sum();
            assert_eq!(
                covered_width, length,
                "length {} with {} panes must cover exactly without 1-pixel drift",
                length, count
            );

            assert_contained(area, &placements[0]);
            assert_contained(area, &placements[count - 1]);
        }
    }
}

// ============================================================================
// Group 3: Zero-window and single-window edge cases
// ============================================================================

#[test]
fn zero_window_edge_case_across_all_18_layouts() {
    let normal_area = rect(0, 0, 1920, 1080);
    let negative_area = rect(-1920, -1080, 1920, 1080);
    let minimal_area = rect(10, 10, 1, 1);
    let areas = [normal_area, negative_area, minimal_area];

    let options = default_options();
    let margins_variations = [
        WindowFrameMargins::default(),
        WindowFrameMargins {
            enabled: true,
            smart: true,
            size: 10,
        },
        WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 15,
        },
    ];

    for layout in LayoutId::ALL {
        for area in areas {
            let empty_res = compute_layout(layout, area, &[], &options);
            assert_eq!(
                empty_res,
                Ok(Vec::new()),
                "layout {:?} on area {:?} must produce Ok(vec![]) for 0 windows",
                layout,
                area
            );

            for margin in margins_variations {
                let margin_res = compute_layout_with_margins(LayoutRequest {
                    frame_margins: margin,
                    global_visible_window_count: 0,
                    ..LayoutRequest::new(layout, area, &[], &options)
                });
                assert_eq!(
                    margin_res,
                    Ok(Vec::new()),
                    "layout {:?} with margins on area {:?} must produce Ok(vec![]) for 0 windows",
                    layout,
                    area
                );
            }
        }
    }
}

#[test]
fn single_window_fullscreen_coverage_without_margins() {
    let test_areas = [
        rect(0, 0, 1920, 1080),
        rect(-1920, -1080, 1920, 1080),
        rect(100, 200, 800, 600),
    ];
    let windows = tiles(1);
    let options = default_options();

    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            continue;
        }

        for area in test_areas {
            let placements = compute_layout(layout, area, &windows, &options)
                .expect("single window layout computation must succeed");

            assert_eq!(placements.len(), 1);
            if layout == LayoutId::FourColumnLeft {
                let quarter = (area.width() as f64 / 4.0).round() as u32;
                assert_eq!(
                    placements[0].frame,
                    rect(area.x() + quarter as i32, area.y(), quarter, area.height())
                );
            } else if layout == LayoutId::FourColumnRight {
                let quarter = (area.width() as f64 / 4.0).round() as u32;
                assert_eq!(
                    placements[0].frame,
                    rect(
                        area.x() + (quarter * 2) as i32,
                        area.y(),
                        quarter,
                        area.height()
                    )
                );
            } else if layout == LayoutId::Centered {
                let width = area.width() * 60 / 100;
                let x = area.x() + ((area.width() - width) / 2) as i32;
                assert_eq!(placements[0].frame, rect(x, area.y(), width, area.height()));
            } else {
                assert_eq!(
                    placements[0].frame, area,
                    "layout {:?} single window frame must cover entire area {:?}",
                    layout, area
                );
            }
        }
    }
}

#[test]
fn single_window_with_smart_margins_vs_normal_margins() {
    let area = rect(100, 200, 1000, 800);
    let windows = tiles(1);
    let options = default_options();

    // 1. Smart margins enabled with 1 visible window -> margins removed
    let smart_margins = WindowFrameMargins {
        enabled: true,
        smart: true,
        size: 10,
    };
    let smart_placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: smart_margins,
        global_visible_window_count: 1,
        ..LayoutRequest::new(LayoutId::Tall, area, &windows, &options)
    })
    .expect("smart margins layout must compute");
    assert_eq!(smart_placements[0].frame, area);

    // 2. Normal margins enabled with 1 visible window -> margins applied (even size)
    let normal_margins_even = WindowFrameMargins {
        enabled: true,
        smart: false,
        size: 10,
    };
    let normal_even_placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: normal_margins_even,
        global_visible_window_count: 1,
        ..LayoutRequest::new(LayoutId::Tall, area, &windows, &options)
    })
    .expect("normal even margins layout must compute");
    assert_eq!(normal_even_placements[0].frame, rect(110, 210, 980, 780));

    // 3. Normal margins enabled with odd margin size -> complementary split preserves full gap
    let normal_margins_odd = WindowFrameMargins {
        enabled: true,
        smart: false,
        size: 7,
    };
    let normal_odd_placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: normal_margins_odd,
        global_visible_window_count: 1,
        ..LayoutRequest::new(LayoutId::Tall, area, &windows, &options)
    })
    .expect("normal odd margins layout must compute");
    assert_eq!(normal_odd_placements[0].frame, rect(107, 207, 986, 786));
}

#[test]
fn single_window_minimum_size_constraints() {
    let area = rect(0, 0, 400, 300);
    let windows = tiles(1);
    let options = default_options();

    // WindowMinimumSize exceeding area yields LayoutError::WindowExceedsArea
    let excessive_request = LayoutRequest {
        width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
        width_limits: tessera_core::layout::WidthLimits::DEFAULT,
        layout: LayoutId::Tall,
        area,
        windows: &windows,
        options: &options,
        frame_margins: WindowFrameMargins::default(),
        global_visible_window_count: 1,
        minimum_size: WindowMinimumSize {
            width: 500,
            height: 300,
        },
        smart_gaps: Default::default(),
        zoomed: false,

        ceiling_widths: &[],
        ceiling_heights: &[],
    };
    let err = compute_layout_with_floors(excessive_request, &[], &[])
        .expect_err("excessive minimum width must fail");
    assert_eq!(err, LayoutError::DegenerateGeometry);

    // WindowMinimumSize fitting area succeeds
    let valid_request = LayoutRequest {
        width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
        width_limits: tessera_core::layout::WidthLimits::DEFAULT,
        layout: LayoutId::Tall,
        area,
        windows: &windows,
        options: &options,
        frame_margins: WindowFrameMargins::default(),
        global_visible_window_count: 1,
        minimum_size: WindowMinimumSize {
            width: 200,
            height: 150,
        },
        smart_gaps: Default::default(),
        zoomed: false,

        ceiling_widths: &[],
        ceiling_heights: &[],
    };
    let placements = compute_layout_with_floors(valid_request, &[], &[])
        .expect("valid minimum size must succeed");
    assert_eq!(placements[0].frame, area);
}

// ============================================================================
// Group 4: Aspect ratio preservation for floating exceptions
// ============================================================================

#[test]
fn floating_window_aspect_ratio_preserved_on_multi_head_translation() {
    let source_4k = rect(0, 0, 3840, 2160);
    let target_1440p = rect(3840, 0, 2560, 1440);
    let target_1080p_negative = rect(-1920, 0, 1920, 1080);
    let target_16_10_negative_y = rect(0, -1200, 1920, 1200);

    let sources = [
        source_4k,
        target_1440p,
        target_1080p_negative,
        target_16_10_negative_y,
    ];

    let floating_windows = [
        // 16:9 aspect ratio
        rect(100, 100, 640, 360),
        rect(200, 200, 1280, 720),
        rect(0, 0, 1920, 1080),
        // 4:3 aspect ratio
        rect(50, 80, 800, 600),
        rect(120, 150, 1024, 768),
        // 1:1 square
        rect(300, 300, 500, 500),
        // 9:16 portrait
        rect(400, 100, 540, 960),
        // Oversized window that exceeds every target dimension
        rect(0, 0, 3000, 2000),
    ];
    for frame in floating_windows {
        let initial_aspect = frame.width() as f64 / frame.height() as f64;

        for target in [target_1440p, target_1080p_negative, target_16_10_negative_y] {
            if frame.width() <= target.width() && frame.height() <= target.height() {
                let translated = translate_frame(frame, &sources, target);

                assert_eq!(translated.width(), frame.width());
                assert_eq!(translated.height(), frame.height());

                let translated_aspect = translated.width() as f64 / translated.height() as f64;
                assert!(
                    (translated_aspect - initial_aspect).abs() < f64::EPSILON,
                    "aspect ratio must be byte-exact preserved when translated to target {:?}",
                    target
                );

                assert!(translated.x() >= target.x());
                assert!(translated.y() >= target.y());
                assert!(
                    translated.x() + translated.width() as i32
                        <= target.x() + target.width() as i32
                );
                assert!(
                    translated.y() + translated.height() as i32
                        <= target.y() + target.height() as i32
                );
            } else {
                let translated = translate_frame(frame, &sources, target);
                assert_eq!(translated.width(), target.width());
                assert_eq!(translated.height(), target.height());
                assert_eq!(translated.x(), target.x());
                assert_eq!(translated.y(), target.y());
            }
        }
    }
}

#[test]
fn floating_translation_boundary_clamping_preserves_dimensions() {
    let source = rect(0, 0, 1920, 1080);
    let target = rect(-1920, -1080, 1920, 1080);
    let sources = [source];

    // Window positioned near bottom-right edge of source display
    let edge_window = rect(1500, 800, 600, 400);

    let translated = translate_frame(edge_window, &sources, target);

    assert_eq!(translated.width(), 600);
    assert_eq!(translated.height(), 400);

    assert!(translated.x() >= target.x());
    assert!(translated.y() >= target.y());
    assert_eq!(
        translated.x() + translated.width() as i32,
        target.x() + target.width() as i32
    );
    assert_eq!(
        translated.y() + translated.height() as i32,
        target.y() + target.height() as i32
    );
}

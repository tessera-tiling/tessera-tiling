// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{
    DpiError, EdgeBand, EdgeReservation, Edges, FractionalFrame, FrameError, Insets, LayoutError,
    LayoutMonitor, MonitorBounds, Point, RationalScale, Rect, disambiguate_monitor_names,
    frame_to_rect, monitor_for, monitor_for_observed, place_layout, rounded_dimension,
    screen_frame_to_rect, translate_frame, work_area, work_area_or_frame,
};

use crate::geometry::rects::rect;

#[test]
fn intersection_returns_exact_overlap_and_rejects_touching_or_disjoint_rectangles() {
    let area = rect(0, 0, 100, 80);

    assert_eq!(
        area.intersection(rect(40, 30, 100, 70)),
        Some(rect(40, 30, 60, 50))
    );
    assert_eq!(area.intersection(rect(100, 10, 15, 15)), None);
    assert_eq!(area.intersection(rect(10, 80, 15, 15)), None);
    assert_eq!(area.intersection(rect(120, 90, 10, 10)), None);
}

#[test]
fn inset_applies_all_edges_and_rejects_empty_or_unrepresentable_results() {
    assert_eq!(
        rect(-10, -20, 100, 60).inset(Insets {
            top: 5,
            right: 20,
            bottom: 10,
            left: 15,
        }),
        Some(rect(5, -15, 65, 45))
    );
    assert_eq!(
        rect(0, 0, 5, 5).inset(Insets {
            top: 0,
            right: 0,
            bottom: 0,
            left: 5,
        }),
        None
    );
    assert_eq!(
        rect(0, 0, 5, 5).inset(Insets {
            top: 2,
            right: 0,
            bottom: 3,
            left: 0,
        }),
        None
    );
    assert_eq!(
        rect(0, 0, 10, 10).inset(Insets {
            top: 0,
            right: u32::MAX,
            bottom: 0,
            left: u32::MAX,
        }),
        None
    );
    assert_eq!(
        rect(i32::MAX - 1, 0, 10, 10).inset(Insets {
            top: 0,
            right: 0,
            bottom: 0,
            left: 2,
        }),
        None
    );
}

#[test]
fn intersection_handles_negative_origins_and_edges_past_i32_limits() {
    assert_eq!(
        rect(-100, -50, 100, 80).intersection(rect(-70, -40, 60, 40)),
        Some(rect(-70, -40, 60, 40))
    );

    let wide = rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX);
    assert_eq!(
        wide.intersection(rect(i32::MAX - 1, i32::MAX - 1, 8, 8)),
        Some(rect(i32::MAX - 1, i32::MAX - 1, 1, 1))
    );
}

#[test]
fn translate_frame_preserves_offset_and_clamps_to_target() {
    let left = rect(0, 0, 1000, 800);
    let right = rect(1000, 0, 500, 400);

    let moved = translate_frame(rect(100, 50, 300, 200), &[left, right], right);
    assert_eq!(moved, rect(1100, 50, 300, 200));

    // Too large and too far right: clamped inside the smaller target.
    let moved = translate_frame(rect(900, 700, 800, 600), &[left, right], right);
    assert_eq!(moved, rect(1000, 0, 500, 400));

    // Unknown source keeps the target origin.
    let moved = translate_frame(rect(-5000, -5000, 100, 100), &[left], right);
    assert_eq!(moved, rect(1000, 0, 100, 100));
}

fn monitor(key: u64, bounds: Rect, primary: bool) -> MonitorBounds {
    MonitorBounds {
        key,
        bounds,
        primary,
    }
}

fn layout_monitor(key: u64, bounds: Rect, primary: bool, dpi: u32) -> LayoutMonitor {
    LayoutMonitor {
        monitor: monitor(key, bounds, primary),
        scale: RationalScale::from_dpi(dpi, dpi).expect("dpi"),
    }
}

fn origins(monitors: &[LayoutMonitor]) -> Vec<(usize, Point)> {
    place_layout(monitors)
        .expect("layout")
        .into_iter()
        .map(|placed| (placed.index, placed.origin))
        .collect()
}

#[test]
fn dpi_gives_an_exact_scale_and_refuses_zero_and_anisotropic() {
    assert_eq!(
        RationalScale::from_dpi(144, 144),
        Ok(RationalScale::new(3, 2).expect("scale"))
    );
    assert_eq!(
        RationalScale::from_dpi(96, 0),
        Err(DpiError::Zero { x: 96, y: 0 })
    );
    assert_eq!(
        RationalScale::from_dpi(96, 120),
        Err(DpiError::Anisotropic { x: 96, y: 120 })
    );
}

#[test]
fn layout_scales_the_offset_with_the_dpi_of_each_side() {
    let monitors = [
        layout_monitor(1, rect(0, 0, 1920, 1080), true, 96),
        layout_monitor(2, rect(1920, 0, 3840, 2160), false, 192),
        layout_monitor(3, rect(-2880, 0, 2880, 1620), false, 144),
    ];
    assert_eq!(
        origins(&monitors),
        vec![
            (2, Point::new(-1920, 0)),
            (0, Point::new(0, 0)),
            (1, Point::new(1920, 0)),
        ]
    );
}

#[test]
fn layout_anchors_a_corner_contact_at_the_corner() {
    let monitors = [
        layout_monitor(1, rect(0, 0, 1920, 1080), true, 96),
        layout_monitor(2, rect(1920, 1080, 1920, 1080), false, 96),
    ];
    assert_eq!(
        origins(&monitors),
        vec![(0, Point::new(0, 0)), (1, Point::new(1920, 1080))]
    );
}

#[test]
fn layout_prefers_an_edge_contact_over_an_earlier_corner_contact() {
    // `diagonal` (key 2) touches the primary at a corner and `beside` (key 3) at an edge.
    // `diagonal` also shares an edge with `beside`, so it must hang from `beside`, not from
    // the corner of the primary, whose logical size is half of its physical size.
    let monitors = [
        layout_monitor(1, rect(0, 0, 100, 100), true, 192),
        layout_monitor(2, rect(100, 100, 100, 100), false, 96),
        layout_monitor(3, rect(100, 0, 100, 100), false, 96),
    ];
    assert_eq!(
        origins(&monitors),
        vec![
            (0, Point::new(0, 0)),
            (2, Point::new(50, 0)),
            (1, Point::new(50, 100)),
        ]
    );
}

#[test]
fn layout_rejects_a_gap_and_accepts_no_monitors() {
    let monitors = [
        layout_monitor(1, rect(0, 0, 100, 100), true, 96),
        layout_monitor(2, rect(101, 0, 100, 100), false, 96),
    ];
    assert_eq!(place_layout(&monitors), Err(LayoutError::Unanchored));
    assert_eq!(place_layout(&[]), Ok(Vec::new()));
}

#[test]
fn layout_without_a_primary_roots_at_the_first_monitor_in_order() {
    // Listed right to left; the leftmost, with the smaller key on a tie, is the root.
    let monitors = [
        layout_monitor(9, rect(1920, 0, 1920, 1080), false, 96),
        layout_monitor(5, rect(0, 0, 1920, 1080), false, 96),
    ];
    assert_eq!(
        origins(&monitors),
        vec![(1, Point::new(0, 0)), (0, Point::new(1920, 0))]
    );
    let tied = [
        layout_monitor(9, rect(0, 0, 1920, 1080), false, 96),
        layout_monitor(5, rect(0, 0, 1920, 1080), false, 96),
    ];
    assert_eq!(place_layout(&tied), Err(LayoutError::Unanchored));
}

#[test]
fn monitor_for_gives_an_overlap_tie_to_the_smallest_key() {
    let monitors = [
        monitor(7, rect(0, 0, 100, 100), false),
        monitor(3, rect(100, 0, 100, 100), false),
    ];
    // Half of the target on each monitor.
    let target = rect(50, 0, 100, 100);
    assert_eq!(monitor_for(target, &monitors), Some(1));
    assert_eq!(monitor_for(target, &monitors[..1]), Some(0));
}

#[test]
fn monitor_for_gives_a_corner_overlap_to_the_larger_share() {
    let monitors = [
        monitor(1, rect(0, 0, 100, 100), false),
        monitor(2, rect(100, 0, 100, 100), false),
        monitor(3, rect(0, 100, 100, 100), false),
        monitor(4, rect(100, 100, 100, 100), false),
    ];
    // The target meets the four monitors at their shared corner. The first rectangle covers
    // them equally, so the smallest key wins; the others cover two monitors more than the
    // rest, and the smaller key of that pair wins.
    assert_eq!(monitor_for(rect(90, 90, 20, 20), &monitors), Some(0));
    assert_eq!(monitor_for(rect(70, 90, 40, 20), &monitors), Some(0));
    assert_eq!(monitor_for(rect(90, 90, 40, 20), &monitors), Some(1));
}

#[test]
fn monitor_for_falls_back_to_the_primary_then_the_first_monitor() {
    let away = rect(5000, 5000, 10, 10);
    let with_primary = [
        monitor(1, rect(0, 0, 100, 100), false),
        monitor(2, rect(100, 0, 100, 100), true),
    ];
    assert_eq!(monitor_for(away, &with_primary), Some(1));
    let without_primary = [
        monitor(1, rect(0, 0, 100, 100), false),
        monitor(2, rect(100, 0, 100, 100), false),
    ];
    assert_eq!(monitor_for(away, &without_primary), Some(0));
    assert_eq!(monitor_for(away, &[]), None);
}

#[test]
fn monitor_for_observed_takes_the_monitor_holding_the_center() {
    let monitors = [
        monitor(1, rect(0, 0, 100, 100), false),
        monitor(2, rect(100, 0, 100, 100), false),
    ];
    // The frame spans 40..140: the center 90 is on the first.
    assert_eq!(
        monitor_for_observed(rect(40, 0, 100, 10), &monitors),
        Some(0)
    );
    // The frame spans 60..160: the center 110 is on the second.
    assert_eq!(
        monitor_for_observed(rect(60, 0, 100, 10), &monitors),
        Some(1)
    );
    // Off every monitor: the smallest key, whatever the order.
    let reversed = [monitors[1], monitors[0]];
    assert_eq!(
        monitor_for_observed(rect(900, 900, 10, 10), &reversed),
        Some(1)
    );
}

#[test]
fn frame_to_rect_tolerates_one_pixel_at_each_edge_and_clips_it() {
    let screen = rect(0, 0, 1000, 800);
    let frame = |x: f64, y: f64, width: f64, height: f64| FractionalFrame::new(x, y, width, height);
    assert_eq!(
        frame_to_rect(&frame(-1.0, -1.0, 1002.0, 802.0), screen),
        Ok(screen)
    );
    assert!(matches!(
        frame_to_rect(&frame(-2.0, 0.0, 100.0, 100.0), screen),
        Err(FrameError::OutsideScreen { .. })
    ));
    assert!(matches!(
        frame_to_rect(&frame(0.0, 0.0, 1002.0, 800.0), screen),
        Err(FrameError::OutsideScreen { .. })
    ));
    assert!(matches!(
        frame_to_rect(&frame(0.0, 0.0, 1000.0, 802.0), screen),
        Err(FrameError::OutsideScreen { .. })
    ));
}

#[test]
fn frame_to_rect_rounds_edges_so_neighbours_tile_and_rejects_invalid_frames() {
    let screen = rect(0, 0, 1002, 800);
    let columns: Vec<Rect> = [0.0, 250.5, 501.0, 751.5]
        .iter()
        .map(|&x| {
            frame_to_rect(&FractionalFrame::new(x, 0.0, 250.5, 800.0), screen).expect("frame")
        })
        .collect();
    for pair in columns.windows(2) {
        assert_eq!(pair[0].x() + pair[0].width() as i32, pair[1].x());
    }
    let screen = rect(-1920, -100, 1920, 1080);
    assert_eq!(
        frame_to_rect(
            &FractionalFrame::new(-1920.0, -100.0, 960.0, 1080.0),
            screen
        ),
        Ok(rect(-1920, -100, 960, 1080))
    );
    for bad in [
        FractionalFrame::new(f64::NAN, 0.0, 10.0, 10.0),
        FractionalFrame::new(0.0, 0.0, f64::INFINITY, 10.0),
        FractionalFrame::new(0.0, 0.0, -1.0, 10.0),
        FractionalFrame::new(0.0, 0.0, 0.4, 10.0),
        FractionalFrame::new(0.0, 0.0, 1e30, 10.0),
    ] {
        assert!(
            frame_to_rect(&bad, rect(0, 0, 1000, 800)).is_err(),
            "{bad:?}"
        );
    }
    assert_eq!(
        screen_frame_to_rect(&FractionalFrame::new(0.0, 0.0, 0.0, 10.0)),
        Err(FrameError::ScreenFrameInvalid)
    );
}

#[test]
fn margins_are_the_overhang_and_never_negative() {
    let window = Edges::new(100, 100, 508, 408);
    let visible = Edges::new(108, 100, 500, 400);
    let margins = window.margins_beyond(visible);
    assert_eq!(
        margins,
        Insets {
            top: 0,
            right: 8,
            bottom: 8,
            left: 8,
        }
    );
    // A visible frame that sticks out of the window leaves that side at zero.
    assert_eq!(visible.margins_beyond(window), Insets::default());
    assert_eq!(visible.outset(margins), window);
}

#[test]
fn work_area_keeps_a_strut_to_the_monitor_of_its_dock() {
    let root = rect(0, 0, 3840, 1080);
    let left = rect(0, 0, 1920, 1080);
    let right = rect(1920, 0, 1920, 1080);
    let panel = |owner| EdgeReservation {
        top: EdgeBand {
            depth: 32,
            start: 0,
            end: 1920,
        },
        owner,
        ..EdgeReservation::default()
    };
    assert_eq!(
        work_area(left, root, &[panel(Some(left))]),
        Some(rect(0, 32, 1920, 1048))
    );
    assert_eq!(work_area(right, root, &[panel(Some(left))]), Some(right));
    // Its range reaches only the first monitor.
    assert_eq!(work_area(right, root, &[panel(None)]), Some(right));
}

#[test]
fn work_area_or_frame_returns_the_frame_when_the_struts_consume_it() {
    let root = rect(0, 0, 100, 100);
    let full = |depth| EdgeBand {
        depth,
        start: 0,
        end: 100,
    };
    let both = EdgeReservation {
        left: full(60),
        right: full(60),
        ..EdgeReservation::default()
    };
    assert_eq!(work_area(root, root, &[both]), None);
    assert_eq!(work_area_or_frame(root, root, &[both]), root);
}

fn band(depth: u32, start: u32, end: u32) -> EdgeBand {
    EdgeBand { depth, start, end }
}

#[test]
fn work_area_takes_the_largest_inset_per_edge_across_stacked_panels() {
    let root = rect(0, 0, 4480, 1440);
    let monitor = rect(0, 0, 1920, 1080);
    let top = |depth| EdgeReservation {
        top: band(depth, 0, 1920),
        owner: Some(monitor),
        ..EdgeReservation::default()
    };
    // Root-relative: the monitor ends 360px above the root bottom, so a 48px
    // dock needs 360 + 48.
    let bottom = EdgeReservation {
        bottom: band(408, 0, 1920),
        owner: Some(monitor),
        ..EdgeReservation::default()
    };
    assert_eq!(
        work_area(monitor, root, &[top(24), bottom, top(10)]),
        Some(rect(0, 24, 1920, 1008))
    );
}

#[test]
fn work_area_insets_a_right_monitor_by_a_root_relative_left_strut() {
    let root = rect(0, 0, 4480, 1440);
    let left = rect(0, 0, 1920, 1080);
    let right = rect(1920, 0, 2560, 1440);
    let panel = EdgeReservation {
        left: band(1980, 0, 1440),
        owner: Some(rect(1920, 0, 60, 1440)),
        ..EdgeReservation::default()
    };
    assert_eq!(work_area(left, root, &[panel]), Some(left));
    assert_eq!(
        work_area(right, root, &[panel]),
        Some(rect(1980, 0, 2500, 1440))
    );
}

#[test]
fn work_area_applies_insets_at_a_negative_origin() {
    let root = rect(0, -1080, 1920, 2160);
    let upper = rect(0, -1080, 1920, 1080);
    let lower = rect(0, 0, 1920, 1080);
    let top = EdgeReservation {
        top: band(30, 0, 1920),
        owner: Some(rect(0, -1080, 1920, 30)),
        ..EdgeReservation::default()
    };
    let bottom = EdgeReservation {
        bottom: band(36, 0, 1920),
        owner: Some(rect(0, 1044, 1920, 36)),
        ..EdgeReservation::default()
    };
    assert_eq!(
        work_area(upper, root, &[top]),
        Some(rect(0, -1050, 1920, 1050))
    );
    assert_eq!(work_area(lower, root, &[top]), Some(lower));
    assert_eq!(
        work_area(lower, root, &[bottom]),
        Some(rect(0, 0, 1920, 1044))
    );
    assert_eq!(work_area(upper, root, &[bottom]), Some(upper));
}

#[test]
fn duplicate_monitor_names_get_a_suffix_in_spatial_order() {
    let names = disambiguate_monitor_names(&[
        (10, r"\\.\DISPLAY1", Point::new(0, 0)),
        (20, r"\\.\DISPLAY1", Point::new(0, 1920)),
        (30, "", Point::new(0, 0)),
        (40, r"\\.\DISPLAY2", Point::new(0, 0)),
    ]);
    assert_eq!(names[&10], r"\\.\DISPLAY1#1");
    assert_eq!(names[&20], r"\\.\DISPLAY1#2");
    assert_eq!(names[&30], "DISPLAY");
    assert_eq!(names[&40], r"\\.\DISPLAY2");
}

#[test]
fn a_dimension_that_rounds_to_zero_is_refused_as_such() {
    assert_eq!(
        rounded_dimension(0.5, "w"),
        Ok(1),
        "0.5 rounds up to one pixel"
    );
    for value in [0.4, 0.0, -0.2] {
        assert_eq!(
            rounded_dimension(value, "w"),
            Err(FrameError::DimensionOutOfRange { field: "w" }),
            "{value}"
        );
    }
    assert_eq!(
        screen_frame_to_rect(&FractionalFrame::new(0.0, 0.0, 0.4, 100.0)),
        Err(FrameError::DimensionOutOfRange {
            field: "screen width"
        })
    );
    let screen = rect(0, 0, 100, 100);
    assert_eq!(
        frame_to_rect(&FractionalFrame::new(0.0, 0.0, 0.4, 10.0), screen),
        Err(FrameError::DimensionOutOfRange { field: "width" })
    );
}
#[test]
fn bottom_left_frame_to_top_left_preserves_global_display_coordinates() {
    use tessera_core::geometry::bottom_left_frame_to_top_left;

    assert_eq!(
        bottom_left_frame_to_top_left(0.0, 70.0, 1440.0, 805.0, 900.0),
        Some(rect(0, 25, 1440, 805))
    );
    assert_eq!(
        bottom_left_frame_to_top_left(0.0, 900.0, 1920.0, 1080.0, 900.0),
        Some(rect(0, -1080, 1920, 1080))
    );
    assert_eq!(
        bottom_left_frame_to_top_left(0.0, -1080.0, 1920.0, 1080.0, 900.0),
        Some(rect(0, 900, 1920, 1080))
    );
    assert_eq!(
        bottom_left_frame_to_top_left(0.0, 0.0, 0.0, 100.0, 900.0),
        None
    );
}

#[test]
fn bottom_left_frame_to_top_left_rounds_and_saturates() {
    use tessera_core::geometry::bottom_left_frame_to_top_left;

    assert_eq!(
        bottom_left_frame_to_top_left(-1.5, 1.5, 0.5, 10.5, 10.5),
        Some(rect(-2, -2, 1, 11))
    );
    assert_eq!(
        bottom_left_frame_to_top_left(f64::INFINITY, 0.0, f64::INFINITY, 1.0, 1.0),
        Some(rect(i32::MAX, 0, u32::MAX, 1))
    );
    assert_eq!(
        bottom_left_frame_to_top_left(0.0, 0.0, -5.0, 1.0, 1.0),
        None
    );
}

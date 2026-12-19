// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, WindowMinimumSize,
    compute_layout_with_margins,
};

use super::common::*;
use crate::layouts::geometry::{tile, tiles_of};
use crate::layouts::rects::rect;

#[test]
fn window_frame_margins_apply_before_and_after_layout() {
    let actual = compute_layout_with_margins(LayoutRequest {
        frame_margins: WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 7,
        },
        global_visible_window_count: 1,
        ..LayoutRequest::new(
            LayoutId::Tall,
            rect(0, 0, 1000, 800),
            &tiles_of(&[1, 2]),
            &options(1, 0.5),
        )
    })
    .unwrap();
    assert_eq!(
        actual,
        // A 7px margin keeps 7px to every edge and between the two panes.
        vec![placement(1, 7, 7, 490, 786), placement(2, 504, 7, 489, 786),]
    );
}

#[test]
fn minimum_size_expands_and_centers_after_frame_margins() {
    let actual = compute_layout_with_constraints(
        LayoutId::Tall,
        rect(0, 0, 100, 80),
        &tiles_of(&[1]),
        &options(1, 0.5),
        WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 10,
        },
        1,
        WindowMinimumSize {
            width: 80,
            height: 60,
        },
    )
    .unwrap();
    assert_eq!(actual, vec![placement(1, 10, 10, 80, 60)]);
}

#[test]
fn minimum_size_expansion_must_remain_in_padded_area() {
    let result = compute_layout_with_constraints(
        LayoutId::Tall,
        rect(0, 0, 100, 80),
        &tiles_of(&[1]),
        &options(1, 0.5),
        WindowFrameMargins::default(),
        1,
        WindowMinimumSize {
            width: 101,
            height: 0,
        },
    );
    assert_eq!(result, Err(LayoutError::DegenerateGeometry));
}

#[test]
fn minimum_size_expansion_must_not_grow_into_a_neighbour() {
    // The secondary columns are 167px wide (147px after the 20px margin). A
    // 165px minimum stays inside the area but grows each of them into its
    // neighbour, which must be reported instead of overlapping.
    let result = compute_layout_with_constraints(
        LayoutId::Column,
        rect(0, 0, 1000, 800),
        &tiles_of(&[1, 2, 3, 4]),
        &options(1, 0.5),
        WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 20,
        },
        4,
        WindowMinimumSize {
            width: 165,
            height: 0,
        },
    );
    assert_eq!(result, Err(LayoutError::DegenerateGeometry));

    // A minimum that only reaches into the margin still tiles.
    let fitting = compute_layout_with_constraints(
        LayoutId::Column,
        rect(0, 0, 1000, 800),
        &tiles_of(&[1, 2, 3, 4]),
        &options(1, 0.5),
        WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 20,
        },
        4,
        WindowMinimumSize {
            width: 160,
            height: 0,
        },
    )
    .unwrap();
    for (index, left) in fitting.iter().enumerate() {
        for right in &fitting[index + 1..] {
            assert_eq!(left.frame.intersection(right.frame), None);
        }
    }
}

#[test]
fn minimum_size_keeps_slots_that_share_space_by_design() {
    // Maximized stacks every window on the same slot; the minimum size must
    // not turn that intentional overlap into an error.
    let actual = compute_layout_with_constraints(
        LayoutId::Maximized,
        rect(0, 0, 100, 80),
        &tiles_of(&[1, 2]),
        &options(1, 0.5),
        WindowFrameMargins::default(),
        2,
        WindowMinimumSize {
            width: 50,
            height: 50,
        },
    )
    .unwrap();
    assert_eq!(
        actual,
        vec![placement(1, 0, 0, 100, 80), placement(2, 0, 0, 100, 80)]
    );
}

#[test]
fn minimum_size_origin_overflow_is_a_typed_error() {
    let result = compute_layout_with_constraints(
        LayoutId::Tall,
        rect(i32::MIN, 0, 10, 10),
        &tiles_of(&[1]),
        &options(1, 0.5),
        WindowFrameMargins::default(),
        1,
        WindowMinimumSize {
            width: u32::MAX,
            height: 0,
        },
    );
    assert_eq!(result, Err(LayoutError::DegenerateGeometry));
}

#[test]
fn floating_layout_ignores_minimum_size() {
    let actual = compute_layout_with_constraints(
        LayoutId::Floating,
        rect(0, 0, 10, 10),
        &[tile(1)],
        &options(1, 0.5),
        WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 100,
        },
        1,
        WindowMinimumSize {
            width: 500,
            height: 600,
        },
    )
    .unwrap();
    // FloatingLayout returns no frame assignments.
    assert!(actual.is_empty());
}

#[test]
fn maximized_smart_margins_suppresses_both_margin_stages() {
    let tiles = tiles_of(&[1, 2]);
    let options = LayoutOptions {
        margins: Insets {
            top: 10,
            right: 20,
            bottom: 30,
            left: 40,
        },
        ..options(1, 0.5)
    };
    let margins = WindowFrameMargins {
        enabled: true,
        smart: false,
        size: 7,
    };
    let actual = compute_layout_with_margins(LayoutRequest {
        frame_margins: margins,
        global_visible_window_count: 2,
        ..LayoutRequest::new(LayoutId::Maximized, rect(0, 0, 1000, 800), &tiles, &options)
    })
    .unwrap();
    assert_eq!(
        actual,
        vec![
            placement(1, 47, 17, 926, 746),
            placement(2, 47, 17, 926, 746)
        ]
    );

    let actual = compute_layout_with_margins(LayoutRequest {
        frame_margins: WindowFrameMargins {
            smart: true,
            ..margins
        },
        global_visible_window_count: 2,
        ..LayoutRequest::new(LayoutId::Maximized, rect(0, 0, 1000, 800), &tiles, &options)
    })
    .unwrap();
    assert_eq!(
        actual,
        vec![
            placement(1, 40, 10, 940, 760),
            placement(2, 40, 10, 940, 760)
        ]
    );
}

#[test]
fn window_frame_margin_collapse_is_a_typed_error_and_floating_is_unchanged() {
    let error = compute_layout_with_margins(LayoutRequest {
        frame_margins: WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 10,
        },
        global_visible_window_count: 1,
        ..LayoutRequest::new(
            LayoutId::Maximized,
            rect(0, 0, 5, 5),
            &tiles_of(&[1]),
            &options(1, 0.5),
        )
    })
    .unwrap_err();
    assert_eq!(error, LayoutError::EmptyArea);

    let floating = [tile(1)];
    let actual = compute_layout_with_margins(LayoutRequest {
        frame_margins: WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 10,
        },
        global_visible_window_count: 1,
        ..LayoutRequest::new(
            LayoutId::Floating,
            rect(0, 0, 5, 5),
            &floating,
            &options(1, 0.5),
        )
    })
    .unwrap();
    assert!(actual.is_empty());
}

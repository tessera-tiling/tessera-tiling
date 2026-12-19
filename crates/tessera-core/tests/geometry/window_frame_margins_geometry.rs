// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins, WindowId,
    WindowTile, compute_layout_with_margins,
};

use crate::geometry::rects::rect;

fn tiles(ids: &[u64]) -> Vec<WindowTile> {
    ids.iter()
        .map(|id| WindowTile {
            window: WindowId::new(*id),
        })
        .collect()
}

fn placement(id: u64, x: i32, y: i32, width: u32, height: u32) -> Placement {
    Placement {
        window: WindowId::new(id),
        frame: rect(x, y, width, height),
    }
}

fn options() -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    }
}

fn margins(smart: bool) -> WindowFrameMargins {
    WindowFrameMargins {
        enabled: true,
        smart,
        size: 7,
    }
}

#[test]
fn odd_margin_size_keeps_the_full_gap_at_every_edge() {
    let actual = compute_layout_with_margins(LayoutRequest {
        frame_margins: margins(false),
        global_visible_window_count: 1,
        ..LayoutRequest::new(
            LayoutId::Maximized,
            rect(0, 0, 100, 80),
            &tiles(&[1]),
            &options(),
        )
    })
    .unwrap();

    // 7px to every edge: the odd pixel is not lost to `7 / 2` rounding.
    assert_eq!(actual, vec![placement(1, 7, 7, 86, 66)]);
}

#[test]
fn odd_margin_size_keeps_the_full_gap_between_neighbours() {
    let actual = compute_layout_with_margins(LayoutRequest {
        frame_margins: margins(false),
        global_visible_window_count: 3,
        ..LayoutRequest::new(
            LayoutId::Column,
            rect(0, 0, 101, 80),
            &tiles(&[1, 2, 3]),
            &options(),
        )
    })
    .unwrap();
    let frames: Vec<_> = actual.iter().map(|placement| placement.frame).collect();
    let right = |frame: Rect| frame.x() + frame.width() as i32;

    assert_eq!(frames[0].x(), 7);
    assert_eq!(frames[1].x() - right(frames[0]), 7);
    assert_eq!(frames[2].x() - right(frames[1]), 7);
    assert_eq!(101 - right(frames[2]), 7);
    for frame in frames {
        assert_eq!((frame.y(), frame.height()), (7, 66));
    }
}

#[test]
fn smart_margins_depend_on_global_visible_count_for_tiled_layout() {
    let single = compute_layout_with_margins(LayoutRequest {
        frame_margins: margins(true),
        global_visible_window_count: 1,
        ..LayoutRequest::new(
            LayoutId::Tall,
            rect(0, 0, 100, 80),
            &tiles(&[1]),
            &options(),
        )
    })
    .unwrap();
    let multiple = compute_layout_with_margins(LayoutRequest {
        frame_margins: margins(true),
        global_visible_window_count: 2,
        ..LayoutRequest::new(
            LayoutId::Tall,
            rect(0, 0, 100, 80),
            &tiles(&[1]),
            &options(),
        )
    })
    .unwrap();

    assert_eq!(single, vec![placement(1, 0, 0, 100, 80)]);
    assert_eq!(multiple, vec![placement(1, 7, 7, 86, 66)]);
}

#[test]
fn reports_collapse_at_the_area_inset_stage() {
    assert_eq!(
        compute_layout_with_margins(LayoutRequest {
            frame_margins: margins(false),
            global_visible_window_count: 1,
            ..LayoutRequest::new(
                LayoutId::Maximized,
                rect(0, 0, 6, 6),
                &tiles(&[1]),
                &options(),
            )
        }),
        Err(LayoutError::EmptyArea)
    );
}

#[test]
fn reports_collapse_at_the_frame_inset_stage() {
    // The area keeps a 3x3 interior after its 7px inset; the frame inset of
    // another 7px is what collapses it.
    assert_eq!(
        compute_layout_with_margins(LayoutRequest {
            frame_margins: margins(false),
            global_visible_window_count: 1,
            ..LayoutRequest::new(
                LayoutId::Maximized,
                rect(0, 0, 10, 10),
                &tiles(&[1]),
                &options(),
            )
        }),
        Err(LayoutError::DegenerateGeometry)
    );
}

#[test]
fn fullscreen_smart_margins_are_disabled_even_with_multiple_visible_windows() {
    let actual = compute_layout_with_margins(LayoutRequest {
        frame_margins: margins(true),
        global_visible_window_count: 2,
        ..LayoutRequest::new(
            LayoutId::Maximized,
            rect(0, 0, 100, 80),
            &tiles(&[1, 2]),
            &options(),
        )
    })
    .unwrap();

    assert_eq!(
        actual,
        vec![placement(1, 0, 0, 100, 80), placement(2, 0, 0, 100, 80)]
    );
}

#[test]
fn floating_frames_bypass_both_margin_stages_verbatim() {
    let floating = [WindowTile {
        window: WindowId::new(1),
    }];
    let actual = compute_layout_with_margins(LayoutRequest {
        frame_margins: margins(false),
        global_visible_window_count: 1,
        ..LayoutRequest::new(LayoutId::Floating, rect(0, 0, 1, 1), &floating, &options())
    })
    .unwrap();

    // FloatingLayout returns no frame assignments.
    assert!(actual.is_empty());
}

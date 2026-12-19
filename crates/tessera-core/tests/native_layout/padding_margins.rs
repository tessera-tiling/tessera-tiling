// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, WindowFrameMargins, WindowMinimumSize, WindowTile,
    compute_layout_with_floors,
};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn options(margins: Insets) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins,
    }
}

fn compute(
    layout: LayoutId,
    area: Rect,
    windows: &[WindowTile],
    options: &LayoutOptions,
    frame_margins: WindowFrameMargins,
    minimum_size: WindowMinimumSize,
) -> Result<Vec<tessera_core::layout::Placement>, LayoutError> {
    compute_layout_with_floors(
        tessera_core::layout::LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout,
            area,
            windows,
            options,
            frame_margins,
            global_visible_window_count: windows.len(),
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

#[test]
fn outer_margins_reduce_usable_tiling_area_symmetrically() {
    let actual = compute(
        LayoutId::Maximized,
        rect(10, 20, 300, 200),
        &tiles(1),
        &options(Insets {
            top: 11,
            right: 13,
            bottom: 17,
            left: 19,
        }),
        WindowFrameMargins::default(),
        WindowMinimumSize::default(),
    )
    .unwrap();

    let frame = actual[0].frame;
    assert_eq!((frame.x(), frame.y()), (29, 31));
    assert_eq!((frame.width(), frame.height()), (268, 172));
    assert_eq!(frame.x() - 10, 19);
    assert_eq!(frame.y() - 20, 11);
    assert_eq!(310 - (frame.x() + frame.width() as i32), 13);
    assert_eq!(220 - (frame.y() + frame.height() as i32), 17);
}

#[test]
fn inner_padding_spaces_adjacent_windows_evenly() {
    let actual = compute(
        LayoutId::Column,
        rect(0, 0, 101, 80),
        &tiles(3),
        &options(Insets::default()),
        WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 7,
        },
        WindowMinimumSize::default(),
    )
    .unwrap();
    let [first, second, third] = actual.as_slice() else {
        panic!("expected three placements")
    };
    let right = |frame: Rect| frame.x() + frame.width() as i32;

    assert_eq!(first.frame.x(), 7);
    assert_eq!(second.frame.x() - right(first.frame), 7);
    assert_eq!(third.frame.x() - right(second.frame), 7);
    assert_eq!(101 - right(third.frame), 7);
    assert_eq!((first.frame.y(), first.frame.height()), (7, 66));
    assert_eq!((second.frame.y(), second.frame.height()), (7, 66));
    assert_eq!((third.frame.y(), third.frame.height()), (7, 66));
}

#[test]
fn zero_margin_and_padding_preserve_full_screen_area() {
    let actual = compute(
        LayoutId::Maximized,
        rect(5, 9, 120, 70),
        &tiles(1),
        &options(Insets::default()),
        WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 0,
        },
        WindowMinimumSize::default(),
    )
    .unwrap();

    assert_eq!(actual[0].frame, rect(5, 9, 120, 70));
}

#[test]
fn excessive_outer_margins_return_empty_area_without_underflow() {
    for (width, height, margins) in [
        (
            10,
            20,
            Insets {
                top: 0,
                right: 0,
                bottom: 0,
                left: 11,
            },
        ),
        (
            10,
            20,
            Insets {
                top: 21,
                right: 0,
                bottom: 0,
                left: 0,
            },
        ),
        (
            10,
            20,
            Insets {
                top: 0,
                right: 20,
                bottom: 0,
                left: 0,
            },
        ),
    ] {
        assert_eq!(
            compute(
                LayoutId::Maximized,
                rect(0, 0, width, height),
                &tiles(1),
                &options(margins),
                WindowFrameMargins::default(),
                WindowMinimumSize::default(),
            ),
            Err(LayoutError::EmptyArea)
        );
    }
}

#[test]
fn excessive_minimum_dimensions_fail_safely_instead_of_underflowing() {
    let result = compute(
        LayoutId::Maximized,
        rect(0, 0, 10, 20),
        &tiles(1),
        &options(Insets::default()),
        WindowFrameMargins::default(),
        WindowMinimumSize {
            width: 11,
            height: 21,
        },
    );

    assert_eq!(result, Err(LayoutError::DegenerateGeometry));
}

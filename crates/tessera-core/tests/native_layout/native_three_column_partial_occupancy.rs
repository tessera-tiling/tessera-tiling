// SPDX-License-Identifier: GPL-3.0-or-later
//! The three-column layouts with fewer windows than columns.
//!
//! The reference model bills the tertiary pane last
//! (`tertiaryPaneCount = nonMainCount >> 1`), so a layout with one window
//! short of filling the columns keeps the tertiary column reserved and empty.
//! The empty column still holds its width, which is why the outer margin is
//! only reached on the sides the empty column does not sit on.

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

fn frame_of(placements: &[tessera_core::layout::Placement], index: usize) -> Rect {
    placements[index].frame
}

/// The three-column variants and the column each pane occupies.
const THREE_COLUMN_LAYOUTS: &[LayoutId] = &[
    LayoutId::ThreeColumnLeft,
    LayoutId::MiddleWide,
    LayoutId::ThreeColumnRight,
];

#[test]
fn three_column_layouts_with_two_windows_reserve_the_empty_tertiary_column() {
    // The work area minus the uniform margin is 1904x1064, so the main column
    // takes 952 pixels and the two non-main columns split the 952 leftover
    // into 476 + 476.
    let screen = rect(0, 0, 1920, 1080);
    let margin = 8;
    let options = uniform_margin_options(margin);

    let placements = compute_layout(LayoutId::ThreeColumnLeft, screen, &tiles(2), &options)
        .expect("three-column-left with two windows should succeed");
    assert_eq!(
        placements
            .iter()
            .map(|placement| placement.frame)
            .collect::<Vec<_>>(),
        vec![rect(8, 8, 952, 1064), rect(960, 8, 476, 1064)],
        "the main column holds the first window and the secondary column the second"
    );

    let placements = compute_layout(LayoutId::MiddleWide, screen, &tiles(2), &options)
        .expect("middle-wide with two windows should succeed");
    assert_eq!(
        placements
            .iter()
            .map(|placement| placement.frame)
            .collect::<Vec<_>>(),
        vec![rect(484, 8, 952, 1064), rect(8, 8, 476, 1064)],
        "the main column holds the first window and the secondary column the second"
    );

    let placements = compute_layout(LayoutId::ThreeColumnRight, screen, &tiles(2), &options)
        .expect("three-column-right with two windows should succeed");
    assert_eq!(
        placements
            .iter()
            .map(|placement| placement.frame)
            .collect::<Vec<_>>(),
        vec![rect(960, 8, 952, 1064), rect(8, 8, 476, 1064)],
        "the main column holds the first window and the secondary column the second"
    );
}

#[test]
fn three_column_layouts_with_two_windows_keep_the_outer_margin_where_the_empty_column_is_not() {
    let screen = rect(0, 0, 1920, 1080);
    let margin = 8;

    for &layout in THREE_COLUMN_LAYOUTS {
        let options = uniform_margin_options(margin);
        let placements = compute_layout(layout, screen, &tiles(2), &options)
            .unwrap_or_else(|e| panic!("layout {layout:?} with two windows failed: {e:?}"));

        let bounds = Rect::bounding_box(placements.iter().map(|p| p.frame)).unwrap();
        let (min_x, min_y) = (bounds.x(), bounds.y());
        let (max_bottom, max_right) = (bounds.bottom(), bounds.right());

        assert_eq!(
            min_x - screen.x(),
            margin as i32,
            "the left margin must be M for layout {layout:?} with two windows"
        );
        assert_eq!(
            min_y - screen.y(),
            margin as i32,
            "the top margin must be M for layout {layout:?} with two windows"
        );
        assert_eq!(
            screen.bottom() - max_bottom,
            margin as i32,
            "the bottom margin must be M for layout {layout:?} with two windows"
        );

        // The reserved empty column holds its width, so the right margin is
        // only reached when the empty column is not the rightmost one.
        let reserved_column = match layout {
            LayoutId::ThreeColumnRight => rect(484, 8, 476, 1064),
            _ => rect(1436, 8, 476, 1064),
        };
        for placement in &placements {
            assert_eq!(
                placement.frame.intersection(reserved_column),
                None,
                "the reserved tertiary column must stay empty for layout {layout:?}"
            );
        }

        let right_distance = screen.right() - max_right;
        if layout == LayoutId::ThreeColumnRight {
            assert_eq!(
                right_distance, margin as i32,
                "the main column reaches the right margin for layout {layout:?} with two windows"
            );
        } else {
            assert_eq!(
                right_distance,
                margin as i32 + 476,
                "the reserved empty column keeps the right margin out of reach for layout {layout:?} \
                 with two windows"
            );
        }
    }
}

#[test]
fn three_column_layouts_reach_the_right_margin_once_the_tertiary_column_is_occupied() {
    let screen = rect(0, 0, 1920, 1080);
    let margin = 8;

    for &layout in THREE_COLUMN_LAYOUTS {
        let options = uniform_margin_options(margin);
        let placements = compute_layout(layout, screen, &tiles(3), &options)
            .unwrap_or_else(|e| panic!("layout {layout:?} with three windows failed: {e:?}"));

        let max_right = placements.iter().map(|p| p.frame.right()).max().unwrap();

        assert_eq!(
            screen.right() - max_right,
            margin as i32,
            "with every column occupied the right margin must be M for layout {layout:?}"
        );
    }

    // The main column keeps its own width whatever the window count is.
    let options = uniform_margin_options(margin);
    let placements = compute_layout(LayoutId::ThreeColumnLeft, screen, &tiles(3), &options)
        .expect("three-column-left with three windows should succeed");
    assert_eq!(frame_of(&placements, 0), rect(8, 8, 952, 1064));
}

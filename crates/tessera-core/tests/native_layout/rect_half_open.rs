// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use crate::native_layout::rects::rect;

#[test]
fn rectangles_overlapping_by_one_pixel_intersect_with_one_pixel_width() {
    let a = rect(0, 0, 11, 10);
    let b = rect(10, 0, 10, 10);

    assert_eq!(a.intersection(b), Some(rect(10, 0, 1, 10)));
    assert_eq!(b.intersection(a), Some(rect(10, 0, 1, 10)));
}

#[test]
fn adjacent_layout_windows_tile_without_gaps_or_overlaps() {
    let area = rect(0, 0, 900, 600);
    let tiles = (1..=3)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect::<Vec<_>>();
    let placements = compute_layout(
        LayoutId::ThreeColumnLeft,
        area,
        &tiles,
        &LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 1.0 / 3.0,
            margins: Insets::default(),
        },
    )
    .expect("three-column layout should succeed");
    let frames = placements
        .into_iter()
        .map(|placement| placement.frame)
        .collect::<Vec<_>>();

    assert_eq!(
        frames,
        [
            rect(0, 0, 300, 600),
            rect(300, 0, 300, 600),
            rect(600, 0, 300, 600)
        ]
    );
    for pair in frames.windows(2) {
        assert_eq!(pair[0].intersection(pair[1]), None);
        assert_eq!(pair[0].x() + pair[0].width() as i32, pair[1].x());
    }
    assert_eq!(frames[0].x(), area.x());
    assert_eq!(
        frames[2].x() + frames[2].width() as i32,
        area.x() + area.width() as i32
    );
}

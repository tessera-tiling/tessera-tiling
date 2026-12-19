// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use crate::native_layout::rects::rect;

#[test]
fn half_open_intervals_prevent_one_pixel_boundary_overlaps_in_window_tiling() {
    let total_width = 1920u32;
    let total_height = 1080u32;
    let half_width = total_width / 2;

    let tile_left = rect(0, 0, half_width, total_height);
    let tile_right = rect(half_width as i32, 0, half_width, total_height);

    // Left tile covers x in [0, 960), right tile covers x in [960, 1920)
    assert_eq!(tile_left.x(), 0);
    assert_eq!(tile_left.x() + tile_left.width() as i32, 960);
    assert_eq!(tile_right.x(), 960);
    assert_eq!(tile_right.x() + tile_right.width() as i32, 1920);

    // Exact disjointness: no 1px overlap
    assert_eq!(tile_left.intersection(tile_right), None);
    assert_eq!(tile_right.intersection(tile_left), None);

    // If a 1px boundary overlap were present (tile_left extending by 1px)
    let overlapping_left = rect(0, 0, half_width + 1, total_height);
    assert_eq!(
        overlapping_left.intersection(tile_right),
        Some(rect(half_width as i32, 0, 1, total_height))
    );

    // Verify window tiling via compute_layout satisfies half-open boundary disjointness
    let container = rect(0, 0, total_width, total_height);
    let tiles = [
        WindowTile {
            window: WindowId::new(1),
        },
        WindowTile {
            window: WindowId::new(2),
        },
    ];

    let placements = compute_layout(
        LayoutId::Tall,
        container,
        &tiles,
        &LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            margins: Insets::default(),
        },
    )
    .expect("layout computation must succeed");

    assert_eq!(placements.len(), 2);
    let frame_a = placements[0].frame;
    let frame_b = placements[1].frame;

    assert_eq!(frame_a.intersection(frame_b), None);
    assert_eq!(frame_b.intersection(frame_a), None);
    assert_eq!(frame_a.x() + frame_a.width() as i32, frame_b.x());
    assert_eq!(
        frame_b.x() + frame_b.width() as i32,
        container.x() + container.width() as i32
    );
}

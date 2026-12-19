// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, Placement, WindowTile, compute_layout};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn placements(area: Rect, window_tiles: &[WindowTile]) -> Vec<Placement> {
    compute_layout(
        LayoutId::Tall,
        area,
        window_tiles,
        &LayoutOptions::default(),
    )
    .expect("layout should succeed")
}

fn assert_translation(base: &[Placement], shifted: &[Placement], dx: i32, dy: i32) {
    assert_eq!(shifted.len(), base.len());
    for (original, translated) in base.iter().zip(shifted) {
        assert_eq!(translated.window, original.window);
        assert_eq!(translated.frame.x(), original.frame.x() + dx);
        assert_eq!(translated.frame.y(), original.frame.y() + dy);
        assert_eq!(translated.frame.width(), original.frame.width());
        assert_eq!(translated.frame.height(), original.frame.height());
    }
}

#[test]
fn placements_translate_with_nonzero_work_area_origin() {
    let window_tiles = tiles(4);
    let base = placements(rect(0, 0, 1920, 1080), &window_tiles);

    assert_translation(
        &base,
        &placements(rect(1920, 0, 1920, 1080), &window_tiles),
        1920,
        0,
    );
    assert_translation(
        &base,
        &placements(rect(0, 1080, 1920, 1080), &window_tiles),
        0,
        1080,
    );
    assert_translation(
        &base,
        &placements(rect(0, 32, 1920, 1080), &window_tiles),
        0,
        32,
    );
}

#[test]
fn placements_keep_window_dimensions_under_work_area_translation() {
    let window_tiles = tiles(4);
    let options = LayoutOptions {
        margins: Insets {
            top: 12,
            right: 20,
            bottom: 16,
            left: 8,
        },
        ..LayoutOptions::default()
    };
    let origin = compute_layout(
        LayoutId::Tall,
        rect(0, 0, 1920, 1080),
        &window_tiles,
        &options,
    )
    .expect("origin layout should succeed");
    let translated = compute_layout(
        LayoutId::Tall,
        rect(1920, 1080, 1920, 1080),
        &window_tiles,
        &options,
    )
    .expect("translated layout should succeed");

    assert_translation(&origin, &translated, 1920, 1080);
}

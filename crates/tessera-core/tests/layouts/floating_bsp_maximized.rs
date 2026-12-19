// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::common::*;
use crate::layouts::geometry::{tile, tiles_of};
use crate::layouts::rects::rect;

#[test]
fn maximized_stacks_every_window_on_the_inset_area() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Maximized, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 1000, 800),
            placement(2, 0, 0, 1000, 800),
            placement(3, 0, 0, 1000, 800),
        ]
    );
    assert_eq!(
        placements[0].frame.intersection(placements[2].frame),
        Some(placements[0].frame),
        "maximized overlap is intentional"
    );
}

#[test]
fn floating_places_nothing_and_leaves_the_windows_where_the_user_put_them() {
    let area = rect(0, 0, 1000, 800);
    let tiles = vec![tile(1), tile(2), tile(3)];

    let placements = place(LayoutId::Floating, area, &tiles, options(1, 1.5));

    assert!(placements.is_empty());
}

#[test]
fn floating_ignores_margins_and_an_empty_inset() {
    let area = rect(0, 0, 10, 10);
    let tiles = vec![tile(1)];
    let opts = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
    };

    assert_eq!(
        compute_layout(LayoutId::Floating, area, &tiles, &opts),
        Ok(vec![])
    );
}

#[test]
fn bsp_cascades_windows_down_the_remaining_half() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Bsp, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 500, 800),
            placement(2, 500, 0, 500, 400),
            placement(3, 500, 400, 500, 400),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn bsp_portrait_and_square_frames_split_top_and_bottom() {
    let portrait = rect(0, 0, 800, 1000);
    let portrait_tiles = tiles_of(&[1, 2]);
    assert_eq!(
        place(LayoutId::Bsp, portrait, &portrait_tiles, options(1, 0.5)),
        vec![placement(1, 0, 0, 800, 500), placement(2, 0, 500, 800, 500)]
    );

    let square = rect(0, 0, 800, 800);
    let square_tiles = tiles_of(&[1, 2]);
    assert_eq!(
        place(LayoutId::Bsp, square, &square_tiles, options(1, 0.5)),
        vec![placement(1, 0, 0, 800, 400), placement(2, 0, 400, 800, 400)]
    );
}

#[test]
fn bsp_single_window_fills_the_area() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[9]);

    assert_eq!(
        place(LayoutId::Bsp, area, &tiles, options(1, 0.5)),
        vec![placement(9, 0, 0, 1000, 800)]
    );
}

#[test]
fn bsp_five_windows_tile_the_area_exactly() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4, 5]);

    let placements = place(LayoutId::Bsp, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 500, 800),
            placement(2, 500, 0, 500, 400),
            placement(3, 500, 400, 250, 400),
            placement(4, 750, 400, 250, 200),
            placement(5, 750, 600, 250, 200),
        ]
    );
    assert_inside(area, &placements);

    let covered: u64 = placements
        .iter()
        .map(|p| u64::from(p.frame.width()) * u64::from(p.frame.height()))
        .sum();
    assert_eq!(covered, u64::from(area.width()) * u64::from(area.height()));

    for (index, first) in placements.iter().enumerate() {
        for second in &placements[index + 1..] {
            assert_eq!(
                first.frame.intersection(second.frame),
                None,
                "{first:?} overlaps {second:?}"
            );
        }
    }
}

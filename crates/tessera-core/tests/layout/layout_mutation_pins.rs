// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavior pins for layout boundaries that no other test reaches: learned
//! height floors on the wide main row, square work areas for the two-pane
//! layouts, over-long and uneven weights, a tiny main-pane ratio and the
//! lower clamp of a BSP split position.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::bsp::BspTree;
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins, WindowId,
    WindowMinimumSize, WindowTile, compute_layout, compute_layout_with_floors,
    compute_layout_with_weights,
};

use crate::layout::rects::rect;

fn tiles(count: u64) -> Vec<WindowTile> {
    (0..count)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect()
}

fn options(ratio: f64) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: ratio,
        margins: Insets::default(),
    }
}

fn frames(placements: &[Placement]) -> Vec<Rect> {
    placements.iter().map(|placement| placement.frame).collect()
}

fn request<'a>(
    layout: LayoutId,
    area: Rect,
    windows: &'a [WindowTile],
    options: &'a LayoutOptions,
) -> LayoutRequest<'a> {
    LayoutRequest {
        width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
        width_limits: tessera_core::layout::WidthLimits::DEFAULT,
        layout,
        area,
        windows,
        options,
        frame_margins: WindowFrameMargins::default(),
        global_visible_window_count: windows.len(),
        minimum_size: WindowMinimumSize::default(),
        smart_gaps: Default::default(),
        zoomed: false,
        ceiling_widths: &[],
        ceiling_heights: &[],
    }
}

#[test]
fn wide_honours_a_learned_height_floor_on_the_main_row() {
    let windows = tiles(2);
    let options = options(0.5);
    let placements = compute_layout_with_floors(
        request(LayoutId::Wide, rect(0, 0, 1000, 1000), &windows, &options),
        &[],
        &[700, 0],
    )
    .expect("a height floor that fits must be honoured");
    assert_eq!(
        frames(&placements),
        vec![rect(0, 0, 1000, 700), rect(0, 700, 1000, 300)]
    );
}

#[test]
fn two_pane_layouts_split_a_square_area_side_by_side() {
    let windows = tiles(2);
    let options = options(0.5);
    let area = rect(0, 0, 900, 900);

    let left = compute_layout(LayoutId::TwoPane, area, &windows, &options).unwrap();
    assert_eq!(
        frames(&left),
        vec![rect(0, 0, 450, 900), rect(450, 0, 450, 900)]
    );

    let right = compute_layout(LayoutId::TwoPaneRight, area, &windows, &options).unwrap();
    assert_eq!(
        frames(&right),
        vec![rect(450, 0, 450, 900), rect(0, 0, 450, 900)]
    );
}

#[test]
fn weights_of_another_window_count_are_ignored() {
    let windows = tiles(2);
    let options = LayoutOptions::default();
    let request = request(LayoutId::Grid, rect(0, 0, 1000, 500), &windows, &options);
    let plain = compute_layout_with_floors(request, &[], &[]).unwrap();
    for weights in [&[900][..], &[900, 100, 500, 500, 500][..]] {
        let stale = compute_layout_with_weights(request, &[], &[], weights).unwrap();
        assert_eq!(plain, stale, "{weights:?}");
    }
}

#[test]
fn uneven_weighted_edges_round_to_the_nearest_pixel() {
    let windows = tiles(2);
    let options = LayoutOptions::default();
    let placements = compute_layout_with_weights(
        request(LayoutId::Grid, rect(0, 0, 1001, 500), &windows, &options),
        &[],
        &[],
        &[500, 300, 500, 500],
    )
    .unwrap();
    assert_eq!(
        frames(&placements),
        vec![rect(0, 0, 626, 500), rect(626, 0, 375, 500)]
    );
}

#[test]
fn a_tiny_main_pane_ratio_keeps_one_pixel_for_the_main_pane() {
    let windows = tiles(2);
    let options = options(0.01);
    let placements = compute_layout(LayoutId::Tall, rect(0, 0, 40, 40), &windows, &options)
        .expect("a tiny ratio must still leave a one pixel main pane");
    assert_eq!(
        frames(&placements),
        vec![rect(0, 0, 1, 40), rect(1, 0, 39, 40)]
    );
}

#[test]
fn set_split_ratio_clamps_both_ends_of_the_usable_range() {
    let mut tree = BspTree::new();
    assert!(tree.insert(WindowId::new(0)));
    assert!(tree.insert(WindowId::new(1)));

    assert!(tree.set_split_ratio(0, 0));
    assert_eq!(tree.split_ratios(), vec![100]);

    assert!(tree.set_split_ratio(0, 5000));
    assert_eq!(tree.split_ratios(), vec![900]);
}

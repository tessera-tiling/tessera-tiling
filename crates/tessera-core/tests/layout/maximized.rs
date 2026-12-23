// SPDX-License-Identifier: GPL-3.0-or-later
//! Maximized keeps the old stack-everything behavior.

use tessera_core::layout::{LayoutId, LayoutOptions, LayoutRequest, compute_layout_with_margins};

use crate::layout::geometry::tiles;
use crate::layout::rects::rect;

fn frames(layout: LayoutId, count: u64) -> Vec<tessera_core::geometry::Rect> {
    let tiles = tiles(count);
    let options = LayoutOptions::default();
    let request = LayoutRequest::new(layout, rect(10, 20, 300, 200), &tiles, &options);
    compute_layout_with_margins(request)
        .expect("the maximized layout places every window")
        .iter()
        .map(|placement| placement.frame)
        .collect()
}

#[test]
fn maximized_stacks_every_window_on_the_area() {
    let area = rect(10, 20, 300, 200);
    assert_eq!(frames(LayoutId::Maximized, 3), vec![area; 3]);
}

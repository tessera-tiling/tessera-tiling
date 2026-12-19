// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

#[test]
fn tall_layout_returns_no_placements_for_empty_window_input() {
    let placements = compute_layout(
        LayoutId::Tall,
        Rect::new(0, 0, 800, 600).expect("test area must be non-empty"),
        &[],
        &LayoutOptions::default(),
    )
    .expect("tall layout should accept empty window input");

    assert!(placements.is_empty());
}

#[test]
fn wide_layout_returns_no_placements_for_empty_window_input() {
    let placements = compute_layout(
        LayoutId::Wide,
        Rect::new(0, 0, 800, 600).expect("test area must be non-empty"),
        &[],
        &LayoutOptions::default(),
    )
    .expect("wide layout should accept empty window input");

    assert!(placements.is_empty());
}

#[test]
fn full_layout_returns_no_placements_for_empty_window_input() {
    let placements = compute_layout(
        LayoutId::Maximized,
        Rect::new(0, 0, 800, 600).expect("test area must be non-empty"),
        &[],
        &LayoutOptions::default(),
    )
    .expect("maximized layout should accept empty window input");

    assert!(placements.is_empty());
}

#[test]
fn grid_layout_returns_no_placements_for_empty_window_input() {
    let placements = compute_layout(
        LayoutId::Grid,
        Rect::new(0, 0, 800, 600).expect("test area must be non-empty"),
        &[],
        &LayoutOptions::default(),
    )
    .expect("grid layout should accept empty window input");

    assert!(placements.is_empty());
}

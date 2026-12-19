// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;

const MAX_WINDOW_COUNT: usize = 64;
const AREA_WIDTH: u32 = 10_000;
const AREA_HEIGHT: u32 = 10_000;

fn area() -> Rect {
    Rect::new(0, 0, AREA_WIDTH, AREA_HEIGHT).expect("test area must be non-empty")
}

fn placements(layout: LayoutId, count: usize) -> Vec<tessera_core::layout::Placement> {
    let windows = tiles(count as u64);
    compute_layout(layout, area(), &windows, &LayoutOptions::default())
        .expect("layout computation must succeed for 0..=64 windows")
}

#[test]
fn tall_layout_placement_count_equals_window_count_for_zero_to_sixty_four_windows() {
    for n in 0..=MAX_WINDOW_COUNT {
        let actual = placements(LayoutId::Tall, n);
        assert_eq!(
            actual.len(),
            n,
            "Tall layout placement count mismatch for N = {n}"
        );
    }
}

#[test]
fn wide_layout_placement_count_equals_window_count_for_zero_to_sixty_four_windows() {
    for n in 0..=MAX_WINDOW_COUNT {
        let actual = placements(LayoutId::Wide, n);
        assert_eq!(
            actual.len(),
            n,
            "Wide layout placement count mismatch for N = {n}"
        );
    }
}

#[test]
fn grid_layout_placement_count_equals_window_count_for_zero_to_sixty_four_windows() {
    for n in 0..=MAX_WINDOW_COUNT {
        let actual = placements(LayoutId::Grid, n);
        assert_eq!(
            actual.len(),
            n,
            "Grid layout placement count mismatch for N = {n}"
        );
    }
}

#[test]
fn full_layout_placement_count_equals_window_count_for_zero_to_sixty_four_windows() {
    for n in 0..=MAX_WINDOW_COUNT {
        let actual = placements(LayoutId::Maximized, n);
        assert_eq!(
            actual.len(),
            n,
            "Full layout placement count mismatch for N = {n}"
        );
    }
}

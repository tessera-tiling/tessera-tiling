// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;

const MAX_WINDOW_COUNT: u64 = 32;
const AREA_WIDTH: u32 = 10_000;
const AREA_HEIGHT: u32 = 10_000;

fn area() -> Rect {
    Rect::new(0, 0, AREA_WIDTH, AREA_HEIGHT).expect("test area must be non-empty")
}

fn placements(layout: LayoutId, count: u64) -> Vec<tessera_core::layout::Placement> {
    let windows = tiles(count);
    compute_layout(layout, area(), &windows, &LayoutOptions::default())
        .expect("layout calculation should complete for 1–32 windows")
}

#[test]
fn every_window_count_from_one_to_32_produces_exactly_that_many_placements() {
    for count in 1..=MAX_WINDOW_COUNT {
        let actual = placements(LayoutId::Tall, count);
        assert_eq!(actual.len(), count as usize, "window count: {count}");
    }
}

#[test]
fn tall_layout_average_slot_height_never_increases_with_window_count() {
    let mut previous_average_height = f64::INFINITY;

    for count in 1..=MAX_WINDOW_COUNT {
        let actual = placements(LayoutId::Tall, count);
        let average_height = actual
            .iter()
            .map(|placement| f64::from(placement.frame.height()))
            .sum::<f64>()
            / actual.len() as f64;

        assert!(
            average_height <= previous_average_height,
            "Tall average slot height increased at {count} windows: {average_height} > {previous_average_height}"
        );
        previous_average_height = average_height;
    }
}

#[test]
fn wide_layout_average_slot_width_never_increases_with_window_count() {
    let mut previous_average_width = f64::INFINITY;

    for count in 1..=MAX_WINDOW_COUNT {
        let actual = placements(LayoutId::Wide, count);
        let average_width = actual
            .iter()
            .map(|placement| f64::from(placement.frame.width()))
            .sum::<f64>()
            / actual.len() as f64;

        assert!(
            average_width <= previous_average_width,
            "Wide average slot width increased at {count} windows: {average_width} > {previous_average_width}"
        );
        previous_average_width = average_width;
    }
}

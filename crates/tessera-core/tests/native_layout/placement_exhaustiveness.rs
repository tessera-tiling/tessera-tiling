// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashSet;

use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

const WINDOW_COUNTS: &[usize] = &[0, 1, 2, 3, 5, 8, 13, 32];

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

#[test]
fn every_tiling_layout_places_each_input_window_exactly_once_for_varied_counts() {
    let area = rect(0, 0, 65_536, 65_536);
    let options = LayoutOptions::default();

    for layout in LayoutId::ALL
        .into_iter()
        .filter(|layout| *layout != LayoutId::Floating)
    {
        for &count in WINDOW_COUNTS {
            let input = tiles(count as u64);
            let placements = compute_layout(layout, area, &input, &options)
                .unwrap_or_else(|error| panic!("{layout:?} failed for {count} windows: {error}"));
            let input_ids: HashSet<_> = input.iter().map(|tile| tile.window).collect();
            let placement_ids: HashSet<_> = placements
                .iter()
                .map(|placement| placement.window)
                .collect();

            assert_eq!(placements.len(), count, "{layout:?} with {count} windows");
            assert_eq!(
                placement_ids.len(),
                placements.len(),
                "duplicate placement ID in {layout:?} with {count} windows"
            );
            assert_eq!(
                placement_ids, input_ids,
                "input window ID dropped or added in {layout:?} with {count} windows"
            );
            for (placement, tile) in placements.iter().zip(&input) {
                assert_eq!(
                    placement.window, tile.window,
                    "{layout:?} changed input order with {count} windows"
                );
            }
        }
    }
}

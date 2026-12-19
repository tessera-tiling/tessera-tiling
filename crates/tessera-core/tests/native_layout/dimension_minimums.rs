// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;

const LAYOUTS: [LayoutId; 4] = [
    LayoutId::Tall,
    LayoutId::Wide,
    LayoutId::Maximized,
    LayoutId::Grid,
];
const AREAS: [(u32, u32); 4] = [(50, 50), (51, 101), (101, 51), (251, 193)];

fn count_for_layout(layout: LayoutId, count: usize) -> usize {
    if layout == LayoutId::Maximized {
        1
    } else {
        count
    }
}

fn options() -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    }
}

fn assert_nonzero_dimensions(layout: LayoutId, area: Rect, count: usize) {
    let windows = tiles(count_for_layout(layout, count) as u64);
    let placements = compute_layout(layout, area, &windows, &options())
        .unwrap_or_else(|error| panic!("{layout:?} with {count} windows in {area:?}: {error}"));

    assert_eq!(
        placements.len(),
        windows.len(),
        "{layout:?} with {count} windows"
    );
    for (i, a) in placements.iter().enumerate() {
        assert_eq!(
            area.intersection(a.frame),
            Some(a.frame),
            "{layout:?} slot not contained in area {area:?}: {:?}",
            a.frame
        );
        if layout != LayoutId::Maximized {
            for b in &placements[i + 1..] {
                assert!(
                    a.frame.intersection(b.frame).is_none(),
                    "{layout:?} with {count} produced overlapping slots: {:?} and {:?}",
                    a.frame,
                    b.frame
                );
            }
        }
    }
}

#[test]
fn all_supported_layouts_keep_nonzero_dimensions_for_counts_one_through_fifty() {
    for layout in LAYOUTS {
        for (width, height) in AREAS {
            let area = Rect::new(0, 0, width, height).expect("area must be non-empty");
            for count in 1..=50 {
                assert_nonzero_dimensions(layout, area, count);
            }
        }
    }
}

#[test]
fn massive_window_counts_clamp_dimensions_to_at_least_one_pixel() {
    for layout in LAYOUTS {
        assert_nonzero_dimensions(
            layout,
            Rect::new(0, 0, 10_000, 10_000).expect("area must be non-empty"),
            10_000,
        );
    }
}

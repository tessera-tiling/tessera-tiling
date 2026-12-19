// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-layout containment/disjointness sweeps over areas, counts and option sets.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn check_slots_contained_and_disjoint(
    layout: LayoutId,
    area: Rect,
    count: u64,
    options: &LayoutOptions,
) {
    let placements = compute_layout(layout, area, &tiles(count), options)
        .expect("layout computation must succeed for valid area and counts");

    assert_eq!(placements.len(), count as usize);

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
                    "{layout:?} produced overlapping slots: {:?} and {:?}",
                    a.frame,
                    b.frame
                );
            }
        }
    }
}

#[test]
fn tall_layout_slots_stay_contained_and_disjoint_across_areas_counts_and_options() {
    let test_areas = [
        rect(0, 0, 1920, 1080),
        rect(50, 50, 1280, 800),
        rect(-100, -200, 2560, 1440),
        rect(10, 20, 800, 600),
        rect(0, 0, 320, 240),
    ];

    let window_counts = [1, 2, 3, 4, 5, 7, 10, 16];

    let option_configs = [
        LayoutOptions::default(),
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.33,
            margins: Insets::default(),
        },
        LayoutOptions {
            main_pane_count: 2,
            main_pane_ratio: 0.65,
            margins: Insets {
                top: 10,
                right: 12,
                bottom: 14,
                left: 16,
            },
        },
    ];

    for area in test_areas {
        for &count in &window_counts {
            for options in &option_configs {
                // If area minus margins is valid, slots must be non-empty
                if let Ok(placements) = compute_layout(LayoutId::Tall, area, &tiles(count), options)
                {
                    assert_eq!(placements.len(), count as usize);
                    for (i, a) in placements.iter().enumerate() {
                        assert_eq!(area.intersection(a.frame), Some(a.frame));
                        for b in &placements[i + 1..] {
                            assert!(a.frame.intersection(b.frame).is_none());
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn wide_layout_slots_stay_contained_and_disjoint_across_areas_counts_and_options() {
    let test_areas = [
        rect(0, 0, 1920, 1080),
        rect(100, 100, 1366, 768),
        rect(-50, 25, 2560, 1600),
        rect(0, 0, 1024, 768),
        rect(0, 0, 400, 300),
    ];

    let window_counts = [1, 2, 3, 4, 5, 8, 12, 16];

    let option_configs = [
        LayoutOptions::default(),
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.4,
            margins: Insets::default(),
        },
        LayoutOptions {
            main_pane_count: 2,
            main_pane_ratio: 0.7,
            margins: Insets {
                top: 8,
                right: 8,
                bottom: 8,
                left: 8,
            },
        },
    ];

    for area in test_areas {
        for &count in &window_counts {
            for options in &option_configs {
                if let Ok(placements) = compute_layout(LayoutId::Wide, area, &tiles(count), options)
                {
                    assert_eq!(placements.len(), count as usize);
                    for (i, a) in placements.iter().enumerate() {
                        assert_eq!(area.intersection(a.frame), Some(a.frame));
                        for b in &placements[i + 1..] {
                            assert!(a.frame.intersection(b.frame).is_none());
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn grid_layout_slots_stay_contained_and_disjoint_across_areas_counts_and_options() {
    let test_areas = [
        rect(0, 0, 1920, 1080),
        rect(0, 0, 1280, 720),
        rect(30, 40, 2048, 1536),
        rect(0, 0, 800, 600),
        rect(0, 0, 300, 300),
    ];

    // Various numbers of windows creating 1x1, 1x2, 2x2, 2x3, 3x3, 3x4, 4x4 grids
    let window_counts = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16];

    let option_configs = [
        LayoutOptions::default(),
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            margins: Insets {
                top: 5,
                right: 5,
                bottom: 5,
                left: 5,
            },
        },
    ];

    for area in test_areas {
        for &count in &window_counts {
            for options in &option_configs {
                if let Ok(placements) = compute_layout(LayoutId::Grid, area, &tiles(count), options)
                {
                    assert_eq!(placements.len(), count as usize);
                    for (i, a) in placements.iter().enumerate() {
                        assert_eq!(area.intersection(a.frame), Some(a.frame));
                        for b in &placements[i + 1..] {
                            assert!(a.frame.intersection(b.frame).is_none());
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn full_layout_slots_stay_contained_in_area_across_areas_counts_and_options() {
    let test_areas = [
        rect(0, 0, 1920, 1080),
        rect(-50, -50, 1440, 900),
        rect(12, 34, 800, 600),
        rect(0, 0, 200, 200),
    ];

    let window_counts = [1, 2, 3, 5, 10, 25];

    let option_configs = [
        LayoutOptions::default(),
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            margins: Insets {
                top: 15,
                right: 15,
                bottom: 15,
                left: 15,
            },
        },
    ];

    for area in test_areas {
        for &count in &window_counts {
            for options in &option_configs {
                if let Ok(placements) =
                    compute_layout(LayoutId::Maximized, area, &tiles(count), options)
                {
                    assert_eq!(placements.len(), count as usize);
                    for a in &placements {
                        assert_eq!(area.intersection(a.frame), Some(a.frame));
                    }
                }
            }
        }
    }
}

#[test]
fn tall_wide_grid_and_full_are_contained_and_disjoint_on_standard_area_for_1_to_12_windows() {
    let area = rect(0, 0, 1920, 1080);
    let opts = LayoutOptions::default();

    for layout in [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Grid,
        LayoutId::Maximized,
    ] {
        for count in 1..=12 {
            check_slots_contained_and_disjoint(layout, area, count, &opts);
        }
    }
}

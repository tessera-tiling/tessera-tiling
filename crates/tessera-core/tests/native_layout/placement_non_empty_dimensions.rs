// SPDX-License-Identifier: GPL-3.0-or-later
//! Placements of non-degenerate computations stay contained in the work area and
//! disjoint (`Rect` itself rejects zero width/height).

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use crate::native_layout::rects::rect;

fn make_tiles(count: u64) -> Vec<WindowTile> {
    (1..=count)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect()
}

fn assert_placements_contained_and_disjoint(
    layout: LayoutId,
    area: Rect,
    placements: &[tessera_core::layout::Placement],
) {
    for (i, a) in placements.iter().enumerate() {
        assert_eq!(
            area.intersection(a.frame),
            Some(a.frame),
            "{layout:?} slot not contained in area {area:?}: {:?}",
            a.frame
        );
        for b in &placements[i + 1..] {
            // Shared panes (Maximized, TwoPane secondary) share identical frames by design.
            assert!(
                a.frame == b.frame || a.frame.intersection(b.frame).is_none(),
                "{layout:?} produced overlapping slots: {:?} and {:?}",
                a.frame,
                b.frame
            );
        }
    }
}

/// Every placement of every layout is contained in the area and distinct placements
/// are disjoint.
#[test]
fn placements_are_contained_and_disjoint_across_layouts() {
    let areas = [
        rect(0, 0, 1920, 1080),
        rect(100, 100, 1280, 720),
        rect(-50, -50, 2560, 1440),
        rect(0, 0, 800, 600),
    ];
    let layouts = [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::TwoPaneRight,
        LayoutId::ThreeColumnLeft,
        LayoutId::ThreeColumnRight,
        LayoutId::FourColumnLeft,
        LayoutId::FourColumnRight,
        LayoutId::Grid,
        LayoutId::Maximized,
        LayoutId::Column,
        LayoutId::Row,
    ];
    let options = LayoutOptions::default();

    for area in areas {
        for layout in layouts {
            for count in [1, 2, 3, 5, 8, 12, 16] {
                let tiles = make_tiles(count);
                let placements = compute_layout(layout, area, &tiles, &options)
                    .expect("non-degenerate layout should compute valid placements");
                assert_eq!(placements.len(), count as usize);
                assert_placements_contained_and_disjoint(layout, area, &placements);
            }
        }
    }
}

/// Tall, Wide, Grid and Full stay contained and disjoint across option variants
#[test]
fn tall_wide_grid_and_full_are_contained_and_disjoint_across_option_variants() {
    let area = rect(0, 0, 1920, 1080);
    let target_layouts = [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Grid,
        LayoutId::Maximized,
    ];
    let option_variants = [
        LayoutOptions::default(),
        LayoutOptions {
            main_pane_count: 1,
            main_pane_ratio: 0.6,
            margins: Insets::default(),
        },
        LayoutOptions {
            main_pane_count: 2,
            main_pane_ratio: 0.5,
            margins: Insets {
                top: 10,
                right: 10,
                bottom: 10,
                left: 10,
            },
        },
    ];

    for layout in target_layouts {
        for options in &option_variants {
            for count in [1, 2, 3, 4, 5, 7, 10, 15, 20] {
                let tiles = make_tiles(count);
                let placements = compute_layout(layout, area, &tiles, options)
                    .expect("layout computation must succeed for non-degenerate area");
                assert_eq!(placements.len(), count as usize);
                assert_placements_contained_and_disjoint(layout, area, &placements);
            }
        }
    }
}

/// Window counts 1 to 50 stay contained and disjoint on 1080p and 4K
#[test]
fn window_counts_1_to_50_are_contained_and_disjoint_on_fhd_and_4k() {
    let area_4k = rect(0, 0, 3840, 2160);
    let area_fhd = rect(0, 0, 1920, 1080);
    let options = LayoutOptions::default();

    for layout in [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Grid,
        LayoutId::Maximized,
    ] {
        for count in 1..=50 {
            let tiles = make_tiles(count);
            let placements_fhd = compute_layout(layout, area_fhd, &tiles, &options)
                .expect("layout computation for 1..=50 windows in 1080p should succeed");
            assert_eq!(placements_fhd.len(), count as usize);
            assert_placements_contained_and_disjoint(layout, area_fhd, &placements_fhd);

            let placements_4k = compute_layout(layout, area_4k, &tiles, &options)
                .expect("layout computation for 1..=50 windows in 4K should succeed");
            assert_eq!(placements_4k.len(), count as usize);
            assert_placements_contained_and_disjoint(layout, area_4k, &placements_4k);
        }
    }
}

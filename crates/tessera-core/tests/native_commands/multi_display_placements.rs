// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use crate::native_commands::rects::rect;

fn tiles(start_id: u64, count: u64) -> Vec<WindowTile> {
    (start_id..(start_id + count))
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect()
}

fn default_options() -> LayoutOptions {
    LayoutOptions {
        margins: Insets::default(),
        ..LayoutOptions::default()
    }
}

const DISPLAY1_AREA: (i32, i32, u32, u32) = (0, 0, 1920, 1080);
const DISPLAY2_AREA: (i32, i32, u32, u32) = (1920, 0, 1920, 1080);

const TEST_LAYOUTS: [LayoutId; 7] = [
    LayoutId::Tall,
    LayoutId::Wide,
    LayoutId::Column,
    LayoutId::Row,
    LayoutId::Maximized,
    LayoutId::Grid,
    LayoutId::Bsp,
];

#[test]
fn placements_stay_strictly_within_their_own_display_bounds() {
    // Staying inside its own display also rules out straddling the boundary between the two.
    for (name, area, first_window) in [
        ("Display 1", DISPLAY1_AREA, 1),
        ("Display 2", DISPLAY2_AREA, 101),
    ] {
        let display = rect(area.0, area.1, area.2, area.3);
        let right_edge = i64::from(area.0) + i64::from(area.2);
        let bottom_edge = i64::from(area.1) + i64::from(area.3);

        for layout in TEST_LAYOUTS {
            for count in 1..=10 {
                let windows = tiles(first_window, count);
                let placements = compute_layout(layout, display, &windows, &default_options())
                    .unwrap_or_else(|err| {
                        panic!("layout {layout:?} with {count} windows failed: {err:?}")
                    });

                assert_eq!(placements.len(), windows.len());
                for p in &placements {
                    let f = p.frame;
                    assert!(
                        f.x() >= area.0,
                        "{name} {layout:?} count {count}: frame.x ({}) must be >= {}",
                        f.x(),
                        area.0
                    );
                    assert!(
                        f.y() >= area.1,
                        "{name} {layout:?} count {count}: frame.y ({}) must be >= {}",
                        f.y(),
                        area.1
                    );
                    let right = i64::from(f.x()) + i64::from(f.width());
                    let bottom = i64::from(f.y()) + i64::from(f.height());
                    assert!(
                        right <= right_edge,
                        "{name} {layout:?} count {count}: frame right ({right}) must be <= {right_edge}"
                    );
                    assert!(
                        bottom <= bottom_edge,
                        "{name} {layout:?} count {count}: frame bottom ({bottom}) must be <= {bottom_edge}"
                    );
                    assert_eq!(f.intersection(display), Some(f));
                }
            }
        }
    }
}

#[test]
fn per_display_layouts_calculate_independently_without_crosstalk() {
    let d1_rect = rect(
        DISPLAY1_AREA.0,
        DISPLAY1_AREA.1,
        DISPLAY1_AREA.2,
        DISPLAY1_AREA.3,
    );
    let d2_rect = rect(
        DISPLAY2_AREA.0,
        DISPLAY2_AREA.1,
        DISPLAY2_AREA.2,
        DISPLAY2_AREA.3,
    );

    let d1_windows = tiles(1, 3);
    let d2_windows = tiles(10, 4);

    // Compute baseline placements in isolation
    let baseline_d1 = compute_layout(LayoutId::Tall, d1_rect, &d1_windows, &default_options())
        .expect("isolated d1 layout");
    let baseline_d2 = compute_layout(LayoutId::Wide, d2_rect, &d2_windows, &default_options())
        .expect("isolated d2 layout");

    // Compute again under different simulated multi-display permutations
    for alternate_count in [0, 1, 2, 8] {
        let alt_windows = tiles(500, alternate_count);
        if alternate_count > 0 {
            let alt_placements =
                compute_layout(LayoutId::Grid, d2_rect, &alt_windows, &default_options())
                    .expect("alternate d2 layout");
            assert_eq!(alt_placements.len(), alternate_count as usize);
        }

        // D1 recomputed must be byte-identical to baseline D1
        let recomputed_d1 =
            compute_layout(LayoutId::Tall, d1_rect, &d1_windows, &default_options())
                .expect("recomputed d1 layout");
        assert_eq!(
            recomputed_d1, baseline_d1,
            "Crosstalk detected: D1 placements altered by D2 operations"
        );
    }

    for alternate_count in [0, 1, 5] {
        let alt_windows = tiles(600, alternate_count);
        if alternate_count > 0 {
            let alt_placements =
                compute_layout(LayoutId::Column, d1_rect, &alt_windows, &default_options())
                    .expect("alternate d1 layout");
            assert_eq!(alt_placements.len(), alternate_count as usize);
        }

        // D2 recomputed must be byte-identical to baseline D2
        let recomputed_d2 =
            compute_layout(LayoutId::Wide, d2_rect, &d2_windows, &default_options())
                .expect("recomputed d2 layout");
        assert_eq!(
            recomputed_d2, baseline_d2,
            "Crosstalk detected: D2 placements altered by D1 operations"
        );
    }
}

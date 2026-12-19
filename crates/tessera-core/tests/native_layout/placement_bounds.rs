// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn options() -> LayoutOptions {
    LayoutOptions {
        margins: Insets::default(),
        ..LayoutOptions::default()
    }
}

#[test]
fn placements_stay_within_work_area_for_window_counts_one_through_twenty() {
    let work_area = rect(-713, 127, 1365, 901);
    let layouts = [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Maximized,
        LayoutId::Grid,
    ];

    for layout in layouts {
        for count in 1..=20 {
            let windows = tiles(count);
            let placements = compute_layout(layout, work_area, &windows, &options())
                .expect("supported layout should succeed");

            assert_eq!(
                placements.len(),
                windows.len(),
                "{layout:?} with {count} windows"
            );
            for placement in placements {
                let frame = placement.frame;
                assert!(
                    frame.x() >= work_area.x(),
                    "{layout:?} with {count} windows: {frame:?}"
                );
                assert!(
                    frame.y() >= work_area.y(),
                    "{layout:?} with {count} windows: {frame:?}"
                );
                assert!(
                    i64::from(frame.x()) + i64::from(frame.width())
                        <= i64::from(work_area.x()) + i64::from(work_area.width()),
                    "{layout:?} with {count} windows: {frame:?} extends past right edge"
                );
                assert!(
                    i64::from(frame.y()) + i64::from(frame.height())
                        <= i64::from(work_area.y()) + i64::from(work_area.height()),
                    "{layout:?} with {count} windows: {frame:?} extends past bottom edge"
                );
                assert_eq!(frame.intersection(work_area), Some(frame));
            }
        }
    }
}

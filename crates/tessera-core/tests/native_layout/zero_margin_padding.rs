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
fn zero_margins_and_padding_make_column_widths_cover_monitor_width() {
    let monitor = rect(0, 0, 901, 701);
    let placements = compute_layout(LayoutId::ThreeColumnLeft, monitor, &tiles(3), &options())
        .expect("column layout should succeed");

    assert_eq!(
        placements
            .iter()
            .map(|placement| placement.frame.width())
            .sum::<u32>(),
        monitor.width()
    );
}

#[test]
fn zero_margins_and_padding_make_row_heights_cover_monitor_height() {
    let monitor = rect(0, 0, 901, 701);
    let placements = compute_layout(LayoutId::Wide, monitor, &tiles(2), &options())
        .expect("wide layout should succeed");

    assert_eq!(
        placements
            .iter()
            .map(|placement| placement.frame.height())
            .sum::<u32>(),
        monitor.height()
    );
}

#[test]
fn zero_margins_and_padding_leave_no_gaps_between_tiled_columns() {
    let placements = compute_layout(
        LayoutId::ThreeColumnLeft,
        rect(0, 0, 901, 701),
        &tiles(3),
        &options(),
    )
    .expect("column layout should succeed");

    for pair in placements.windows(2) {
        assert_eq!(
            pair[0].frame.x() + pair[0].frame.width() as i32,
            pair[1].frame.x()
        );
    }
}

#[test]
fn zero_margins_and_padding_align_outer_edges_with_monitor_boundaries() {
    let monitor = rect(0, 0, 901, 701);
    let placements = compute_layout(LayoutId::ThreeColumnLeft, monitor, &tiles(3), &options())
        .expect("column layout should succeed");

    assert_eq!(placements.first().expect("three placements").frame.x(), 0);
    assert_eq!(placements.first().expect("three placements").frame.y(), 0);
    let last = placements.last().expect("three placements");
    assert_eq!(
        last.frame.x() + last.frame.width() as i32,
        monitor.width() as i32
    );
}

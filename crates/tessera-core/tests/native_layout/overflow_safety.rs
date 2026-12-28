// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, translate_frame};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, compute_layout,
    compute_layout_with_floors,
};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

#[test]
fn large_area_split_preserves_full_width_without_overflow() {
    let area = rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX);
    let placements = compute_layout(LayoutId::Tall, area, &tiles(2), &LayoutOptions::default())
        .expect("split origins are representable");
    assert_eq!(
        placements[0].frame,
        rect(i32::MIN, i32::MIN, 2_147_483_648, u32::MAX)
    );
    assert_eq!(
        placements[1].frame,
        rect(0, i32::MIN, 2_147_483_647, u32::MAX)
    );
    for placement in placements {
        assert_eq!(area.intersection(placement.frame), Some(placement.frame));
    }
}

#[test]
fn large_ratio_product_stays_bounded_and_preserves_width() {
    let area = rect(i32::MIN, 0, u32::MAX, 10);
    let options = LayoutOptions {
        main_pane_ratio: 0.25,
        ..LayoutOptions::default()
    };
    let placements = compute_layout(LayoutId::Tall, area, &tiles(2), &options)
        .expect("large ratio split must be representable");
    assert_eq!(placements[0].frame, rect(i32::MIN, 0, 1_073_741_824, 10));
    assert_eq!(
        placements[1].frame,
        rect(-1_073_741_824, 0, 3_221_225_471, 10)
    );
}

#[test]
fn unrepresentable_split_origin_is_rejected_without_overflow() {
    let area = rect(i32::MAX - 1, 0, u32::MAX, 10);
    assert_eq!(
        compute_layout(LayoutId::Tall, area, &tiles(2), &LayoutOptions::default()),
        Err(LayoutError::DegenerateGeometry)
    );
}

#[test]
fn excessive_padding_and_margin_floor_addition_do_not_wrap() {
    let area = rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX);
    let insets = Insets {
        left: u32::MAX,
        right: u32::MAX,
        ..Insets::default()
    };
    assert_eq!(area.inset(insets), None);
    let options = LayoutOptions {
        margins: insets,
        ..LayoutOptions::default()
    };
    assert_eq!(
        compute_layout(LayoutId::Tall, area, &tiles(2), &options),
        Err(LayoutError::EmptyArea)
    );

    let windows = tiles(2);
    let options = LayoutOptions::default();
    let request = LayoutRequest {
        width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
        width_limits: tessera_core::layout::WidthLimits::DEFAULT,
        layout: LayoutId::Tall,
        area,
        windows: &windows,
        options: &options,
        frame_margins: WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 2,
        },
        global_visible_window_count: windows.len(),
        minimum_size: Default::default(),
        smart_gaps: Default::default(),
        zoomed: false,

        ceiling_widths: &[],
        ceiling_heights: &[],
    };
    assert!(
        matches!(compute_layout_with_floors(request, &[u32::MAX, 0], &[]), Err(error) if error.is_floor_refusal())
    );
}

#[test]
fn maximum_overlap_area_selects_largest_source_without_multiplication_overflow() {
    let frame = rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX);
    let smaller = rect(i32::MIN, i32::MIN, u32::MAX - 1, u32::MAX);
    let target = rect(5, 7, 100, 90);
    assert_eq!(translate_frame(frame, &[smaller, frame], target), target);
}

#[test]
fn translation_clamps_extreme_offsets_to_target() {
    let source = rect(i32::MIN, i32::MIN, u32::MAX, u32::MAX);
    let frame = rect(i32::MAX - 9, i32::MAX - 9, 10, 10);
    let target = rect(i32::MIN, i32::MIN, 100, 80);
    assert_eq!(
        translate_frame(frame, &[source], target),
        rect(i32::MIN + 90, i32::MIN + 70, 10, 10)
    );
}

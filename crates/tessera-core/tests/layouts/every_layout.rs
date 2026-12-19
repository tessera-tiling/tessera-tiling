// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, WindowId, WindowTile,
    compute_layout, compute_layout_with_margins,
};

use super::common::*;
use crate::layouts::geometry::{tile, tiles_of};
use crate::layouts::rects::rect;

#[test]
fn empty_input_returns_empty_output_for_every_layout_id() {
    let area = rect(0, 0, 1000, 800);

    for layout in LayoutId::ALL {
        assert_eq!(
            compute_layout(layout, area, &[], &options(1, 0.5)),
            Ok(Vec::new()),
            "{layout:?}"
        );
    }
}

#[test]
fn placement_order_matches_input_order_for_every_layout_id() {
    let area = rect(0, 0, 1000, 800);
    let tiles = vec![tile(10), tile(11), tile(12)];

    // Floating places nothing by design.
    for layout in LayoutId::ALL
        .into_iter()
        .filter(|l| *l != LayoutId::Floating)
    {
        for opts in [options(1, 0.5), options(2, 0.4)] {
            let placements = place(layout, area, &tiles, opts);
            let ids: Vec<u64> = placements.iter().map(|p| p.window.raw()).collect();
            assert_eq!(ids, vec![10, 11, 12], "{layout:?}");
            assert_eq!(placements.len(), tiles.len(), "{layout:?}");
        }
    }
}

#[test]
fn margins_inset_the_area_exactly_once_for_the_new_layouts() {
    let area = rect(0, 0, 1000, 800);
    let inner = rect(20, 10, 960, 780);
    let margins = Insets {
        top: 10,
        right: 20,
        bottom: 10,
        left: 20,
    };
    let opts = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins,
    };
    let cases = [
        (LayoutId::Column, 3_usize),
        (LayoutId::Row, 3),
        (LayoutId::ThreeColumnLeft, 3),
        (LayoutId::FourColumnLeft, 5),
        (LayoutId::WidescreenTall, 3),
        (LayoutId::Bsp, 3),
    ];

    for (layout, count) in cases {
        let ids: Vec<u64> = (1..=count as u64).collect();
        let tiles = tiles_of(&ids);
        let placements = place(layout, area, &tiles, opts);

        assert_inside(inner, &placements);
        let min_x = placements.iter().map(|p| p.frame.x()).min();
        let min_y = placements.iter().map(|p| p.frame.y()).min();
        let max_right = placements
            .iter()
            .map(|p| p.frame.x() + p.frame.width() as i32)
            .max();
        let max_bottom = placements
            .iter()
            .map(|p| p.frame.y() + p.frame.height() as i32)
            .max();
        assert_eq!(
            (min_x, min_y, max_right, max_bottom),
            (Some(20), Some(10), Some(980), Some(790)),
            "{layout:?} must fill the inset area exactly once"
        );
    }
}

#[test]
fn every_tiling_layout_stays_inside_and_non_empty() {
    let areas = [
        rect(0, 0, 1000, 800),
        rect(0, 0, 800, 1000),
        rect(-1920, -100, 1001, 801),
    ];

    for area in areas {
        for count in 1..=6_u64 {
            let ids: Vec<u64> = (1..=count).collect();
            let tiles = tiles_of(&ids);
            for layout in tiling_layout_ids() {
                for opts in [options(1, 0.5), options(2, 0.35)] {
                    let placements = place(layout, area, &tiles, opts);
                    assert_eq!(placements.len(), tiles.len(), "{layout:?}");
                    assert_inside(area, &placements);
                }
            }
        }
    }
}

#[test]
fn zero_main_pane_count_is_rejected_by_every_layout_id() {
    let area = rect(0, 0, 1000, 800);
    let tiles = vec![tile(1), tile(2), tile(3)];

    for layout in LayoutId::ALL {
        assert_eq!(
            compute_layout(layout, area, &tiles, &options(0, 0.5)),
            Err(LayoutError::InvalidMainPaneCount),
            "{layout:?}"
        );
    }
}

#[test]
fn three_column_left_needs_a_usable_non_main_column() {
    let area = rect(0, 0, 2, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    assert_eq!(
        compute_layout(LayoutId::ThreeColumnLeft, area, &tiles, &options(1, 0.5)),
        Err(LayoutError::DegenerateGeometry)
    );
}

#[test]
fn bsp_with_a_one_pixel_split_axis_is_degenerate() {
    let area = rect(0, 0, 1, 1);
    let tiles = tiles_of(&[1, 2]);

    assert_eq!(
        compute_layout(LayoutId::Bsp, area, &tiles, &options(1, 0.5)),
        Err(LayoutError::DegenerateGeometry)
    );
}

#[test]
fn fixed_layouts_ignore_the_ratio() {
    let area = rect(0, 0, 1000, 800);

    let five = tiles_of(&[1, 2, 3, 4, 5]);
    for layout in [
        LayoutId::FourColumnLeft,
        LayoutId::FourColumnRight,
        LayoutId::Maximized,
        LayoutId::Bsp,
        LayoutId::Grid,
    ] {
        let placements = place(layout, area, &five, options(1, 1.5));
        assert_eq!(placements.len(), five.len(), "{layout:?}");
        assert_inside(area, &placements);
    }

    let tiles = vec![tile(1)];
    assert!(place(LayoutId::Floating, area, &tiles, options(1, 1.5)).is_empty());
}

#[test]
fn four_column_left_keeps_the_quota_split_for_six_windows() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4, 5, 6]);

    let placements = place(LayoutId::FourColumnLeft, area, &tiles, options(1, 0.5));

    // non_main = 5 -> unit = 1, secondary = 1 + 5 % 3 = 3.
    assert_eq!(
        placements,
        vec![
            placement(1, 250, 0, 250, 800),
            placement(2, 500, 0, 250, 267),
            placement(3, 500, 267, 250, 266),
            placement(4, 500, 533, 250, 267),
            placement(5, 0, 0, 250, 800),
            placement(6, 750, 0, 250, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn fullscreen_smart_margins_preserve_screen_padding() {
    let windows = [
        WindowTile {
            window: WindowId::new(1),
        },
        tile(2),
    ];
    let options = LayoutOptions {
        margins: Insets {
            top: 3,
            right: 4,
            bottom: 5,
            left: 6,
        },
        ..LayoutOptions::default()
    };
    let placements = compute_layout_with_margins(LayoutRequest {
        frame_margins: WindowFrameMargins {
            enabled: true,
            smart: true,
            size: 20,
        },
        global_visible_window_count: 2,
        ..LayoutRequest::new(
            LayoutId::Maximized,
            Rect::new(0, 0, 100, 80).unwrap(),
            &windows,
            &options,
        )
    })
    .unwrap();
    assert_eq!(
        placements.iter().map(|p| p.frame).collect::<Vec<_>>(),
        vec![Rect::new(6, 3, 90, 72).unwrap(); 2]
    );
}

#[test]
fn every_layout_but_adaptive_columns_ignores_whether_the_width_was_measured_or_estimated() {
    use tessera_core::layout::OutputWidth;
    let area = rect(0, 0, 1000, 800);
    let tiles = vec![tile(10), tile(11), tile(12)];
    let opts = options(1, 0.5);
    for layout in LayoutId::ALL
        .into_iter()
        .filter(|layout| *layout != LayoutId::AdaptiveColumns)
    {
        let with = |width| {
            compute_layout_with_margins(LayoutRequest {
                width,
                ..LayoutRequest::new(layout, area, &tiles, &opts)
            })
        };
        assert_eq!(
            with(OutputWidth::Measured { mm: 120 }),
            with(OutputWidth::Estimated { mm: 900 }),
            "{layout:?}"
        );
    }
}

#[test]
fn the_width_is_measured_only_from_a_reported_size_and_estimated_at_96_ppi_otherwise() {
    use tessera_core::layout::{ESTIMATE_LOGICAL_PPI, OutputWidth};
    use tessera_core::{PhysicalSize, PhysicalUnknown};
    let reported = PhysicalSize::Reported {
        width_mm: 597,
        height_mm: 336,
    };
    assert_eq!(ESTIMATE_LOGICAL_PPI, 96);
    assert_eq!(
        OutputWidth::from_physical(reported, 2560),
        OutputWidth::Measured { mm: 597 }
    );
    for unknown in [
        PhysicalUnknown::NotProvided,
        PhysicalUnknown::Implausible,
        PhysicalUnknown::Unsupported,
    ] {
        assert_eq!(
            OutputWidth::from_physical(PhysicalSize::Unknown(unknown), 1920),
            OutputWidth::Estimated { mm: 508 },
            "{unknown:?}"
        );
    }
    assert_eq!(OutputWidth::Estimated { mm: 508 }.mm(), 508);
    assert_eq!(
        LayoutRequest::new(
            LayoutId::Tall,
            rect(0, 0, 3840, 1600),
            &[],
            &options(1, 0.5)
        )
        .width,
        OutputWidth::Estimated { mm: 1016 }
    );
}

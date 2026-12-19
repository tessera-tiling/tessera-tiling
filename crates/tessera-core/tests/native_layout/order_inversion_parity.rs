// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, Placement, WindowId, compute_layout};

use super::layout_fixtures::tiles_of;
use crate::native_layout::rects::rect;

fn options(margins: Insets) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins,
    }
}

fn compute(layout: LayoutId, ids: &[u64], area: Rect, margins: Insets) -> Vec<Placement> {
    let window_tiles = tiles_of(ids);
    let opts = options(margins);
    compute_layout(layout, area, &window_tiles, &opts)
        .expect("layout computation must succeed on valid test area")
}

fn assert_double_inversion_parity(layout: LayoutId, ids: &[u64], area: Rect, margins: Insets) {
    let reversed_ids: Vec<u64> = ids.iter().copied().rev().collect();

    // (1) Calculating placements on original window list yields P1
    let p1 = compute(layout, ids, area, margins);

    // (2) Calculating placements on reversed window list yields P2
    let p2 = compute(layout, &reversed_ids, area, margins);

    assert_eq!(p1.len(), ids.len(), "P1 placement count must match input");
    assert_eq!(p2.len(), ids.len(), "P2 placement count must match input");
    assert_eq!(
        p2.iter().map(|p| p.frame).collect::<Vec<_>>(),
        p1.iter().map(|p| p.frame).collect::<Vec<_>>(),
        "P2 frames must match P1 frames for {layout:?}"
    );
    // For N >= 2, P2 must reflect the reversed window ordering
    if ids.len() >= 2 {
        for (i, expected_rev_id) in reversed_ids.iter().enumerate() {
            assert_eq!(
                p2[i].window,
                WindowId::new(*expected_rev_id),
                "P2 slot {i} must host reversed window ID"
            );
        }
    }
}

#[test]
fn tall_layout_frames_are_independent_of_window_order() {
    let area = rect(0, 0, 1920, 1080);
    let margins = Insets::default();
    let window_lists: &[&[u64]] = &[
        &[1],
        &[1, 2],
        &[1, 2, 3],
        &[10, 20, 30, 40],
        &[100, 200, 300, 400, 500],
    ];

    for ids in window_lists {
        assert_double_inversion_parity(LayoutId::Tall, ids, area, margins);
    }
}

#[test]
fn wide_layout_frames_are_independent_of_window_order() {
    let area = rect(0, 0, 1920, 1080);
    let margins = Insets::default();
    let window_lists: &[&[u64]] = &[
        &[1],
        &[1, 2],
        &[1, 2, 3],
        &[10, 20, 30, 40],
        &[100, 200, 300, 400, 500],
    ];

    for ids in window_lists {
        assert_double_inversion_parity(LayoutId::Wide, ids, area, margins);
    }
}

#[test]
fn grid_layout_frames_are_independent_of_window_order() {
    let area = rect(0, 0, 1920, 1080);
    let margins = Insets::default();
    let window_lists: &[&[u64]] = &[
        &[1],
        &[1, 2],
        &[1, 2, 3],
        &[1, 2, 3, 4],
        &[1, 2, 3, 4, 5],
        &[1, 2, 3, 4, 5, 6],
        &[1, 2, 3, 4, 5, 6, 7],
    ];

    for ids in window_lists {
        assert_double_inversion_parity(LayoutId::Grid, ids, area, margins);
    }
}

#[test]
fn full_layout_frames_are_independent_of_window_order() {
    let area = rect(0, 0, 1920, 1080);
    let margins = Insets::default();
    let window_lists: &[&[u64]] = &[
        &[1],
        &[1, 2],
        &[1, 2, 3],
        &[10, 20, 30, 40],
        &[100, 200, 300, 400, 500],
    ];

    for ids in window_lists {
        assert_double_inversion_parity(LayoutId::Maximized, ids, area, margins);
    }
}

#[test]
fn parity_holds_across_varying_margins_and_work_areas() {
    let test_areas = [
        rect(0, 0, 1280, 800),
        rect(100, 50, 1920, 1080),
        rect(-50, -30, 2560, 1440),
        rect(10, 10, 800, 600),
    ];
    let test_margins = [
        Insets::default(),
        Insets {
            top: 10,
            right: 15,
            bottom: 10,
            left: 15,
        },
        Insets {
            top: 24,
            right: 24,
            bottom: 24,
            left: 24,
        },
    ];

    let target_layouts = [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Grid,
        LayoutId::Maximized,
    ];

    let ids = &[7, 14, 21, 28];

    for layout in target_layouts {
        for &area in &test_areas {
            for &margins in &test_margins {
                assert_double_inversion_parity(layout, ids, area, margins);
            }
        }
    }
}

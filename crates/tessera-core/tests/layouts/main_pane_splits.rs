// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutError, LayoutId, LayoutOptions, compute_layout};

use super::common::*;
use crate::layouts::geometry::tiles_of;
use crate::layouts::rects::rect;

#[test]
fn tall_places_main_left_and_secondary_stacked_right() {
    let area = rect(-1920, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Tall, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, -1920, 0, 500, 800),
            placement(2, -1420, 0, 500, 400),
            placement(3, -1420, 400, 500, 400),
        ]
    );
}

#[test]
fn tall_right_places_main_right_and_secondary_bottom_up_on_the_left() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::TallRight, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 500, 0, 500, 800),
            placement(2, 0, 400, 500, 400),
            placement(3, 0, 0, 500, 400),
        ]
    );
}

#[test]
fn wide_places_main_on_top_and_secondary_side_by_side_below() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Wide, area, &tiles, options(1, 0.25));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 1000, 200),
            placement(2, 0, 200, 500, 600),
            placement(3, 500, 200, 500, 600),
        ]
    );
}

#[test]
fn wide_gives_the_whole_width_to_fewer_windows_than_main_panes() {
    let area = rect(0, 0, 900, 600);
    let tiles = tiles_of(&[1]);

    let placements = place(LayoutId::Wide, area, &tiles, options(3, 0.5));

    assert_eq!(placements, vec![placement(1, 0, 0, 900, 600)]);
}

#[test]
fn wide_ignores_reserved_main_panes_beyond_the_window_count() {
    let area = rect(0, 0, 900, 600);
    let tiles = tiles_of(&[1]);

    let placements = place(LayoutId::Wide, area, &tiles, options(usize::MAX, 0.5));
    assert_eq!(placements, vec![placement(1, 0, 0, 900, 600)]);

    let placements = place(LayoutId::Wide, area, &tiles, options(1_801, 0.5));
    assert_eq!(placements, vec![placement(1, 0, 0, 900, 600)]);
}

#[test]
fn two_pane_landscape_places_main_left() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2]);

    let placements = place(LayoutId::TwoPane, area, &tiles, options(1, 0.3));

    assert_eq!(
        placements,
        vec![placement(1, 0, 0, 300, 800), placement(2, 300, 0, 700, 800)]
    );
}

#[test]
fn two_pane_portrait_places_main_on_top() {
    let area = rect(0, 0, 800, 1000);
    let tiles = tiles_of(&[1, 2]);

    let placements = place(LayoutId::TwoPane, area, &tiles, options(1, 0.3));

    assert_eq!(
        placements,
        vec![placement(1, 0, 0, 800, 300), placement(2, 0, 300, 800, 700)]
    );
}

#[test]
fn two_pane_right_landscape_places_main_right() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2]);

    let placements = place(LayoutId::TwoPaneRight, area, &tiles, options(1, 0.3));

    assert_eq!(
        placements,
        vec![placement(1, 700, 0, 300, 800), placement(2, 0, 0, 700, 800)]
    );
}

#[test]
fn two_pane_right_portrait_matches_two_pane() {
    let area = rect(0, 0, 800, 1000);
    let tiles = tiles_of(&[1, 2]);

    let two_pane = place(LayoutId::TwoPane, area, &tiles, options(1, 0.3));
    let two_pane_right = place(LayoutId::TwoPaneRight, area, &tiles, options(1, 0.3));

    assert_eq!(two_pane_right, two_pane);
    assert_eq!(
        two_pane_right,
        vec![placement(1, 0, 0, 800, 300), placement(2, 0, 300, 800, 700)]
    );
}

#[test]
fn single_window_covers_area_for_every_layout() {
    let area = rect(10, 20, 640, 480);
    let tiles = tiles_of(&[42]);

    for layout in SPLIT_PANE_LAYOUTS {
        let placements = place(layout, area, &tiles, options(1, 0.5));
        assert_eq!(
            placements,
            vec![placement(42, 10, 20, 640, 480)],
            "{layout:?}"
        );
        assert_inside(area, &placements);
    }
}

#[test]
fn single_window_ignores_ratio() {
    let area = rect(0, 0, 640, 480);
    let tiles = tiles_of(&[7]);

    for layout in SPLIT_PANE_LAYOUTS.into_iter().chain([
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::WidescreenTall,
        LayoutId::WidescreenTallRight,
    ]) {
        let placements = place(layout, area, &tiles, options(1, 5.5));
        assert_eq!(placements, vec![placement(7, 0, 0, 640, 480)], "{layout:?}");
    }
}

#[test]
fn tall_tall_right_and_wide_never_overlap() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4, 5]);

    for layout in [LayoutId::Tall, LayoutId::TallRight, LayoutId::Wide] {
        let placements = place(layout, area, &tiles, options(2, 0.5));
        assert_eq!(placements.len(), 5, "{layout:?}");
        for (index, first) in placements.iter().enumerate() {
            for second in &placements[index + 1..] {
                assert_eq!(
                    first.frame.intersection(second.frame),
                    None,
                    "{layout:?}: {:?} overlaps {:?}",
                    first,
                    second
                );
            }
        }
        assert_inside(area, &placements);
    }
}

#[test]
fn two_pane_overflow_windows_share_the_secondary_frame_intentionally() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::TwoPane, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 500, 800),
            placement(2, 500, 0, 500, 800),
            placement(3, 500, 0, 500, 800),
        ]
    );
    assert_eq!(
        placements[1].frame.intersection(placements[2].frame),
        Some(placements[1].frame)
    );
}

#[test]
fn non_divisible_height_covers_exactly_with_cumulative_rounding() {
    let area = rect(0, 0, 1000, 801);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Tall, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 500, 801),
            placement(2, 500, 0, 500, 401),
            placement(3, 500, 401, 500, 400),
        ]
    );
    assert_eq!(
        placements[1].frame.height() + placements[2].frame.height(),
        801
    );
    assert_inside(area, &placements);
}

#[test]
fn non_divisible_width_covers_exactly_with_cumulative_rounding() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Wide, area, &tiles, options(3, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 333, 800),
            placement(2, 333, 0, 334, 800),
            placement(3, 667, 0, 333, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn margins_inset_the_area_exactly() {
    let area = rect(0, 0, 1000, 800);
    let margins = Insets {
        top: 10,
        right: 20,
        bottom: 10,
        left: 20,
    };
    let inner = rect(20, 10, 960, 780);
    let tiles = tiles_of(&[1, 2, 3]);
    let opts = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins,
    };

    let placements = place(LayoutId::Tall, area, &tiles, opts);

    assert_eq!(
        placements,
        vec![
            placement(1, 20, 10, 480, 780),
            placement(2, 500, 10, 480, 390),
            placement(3, 500, 400, 480, 390),
        ]
    );
    assert_inside(inner, &placements);
}

#[test]
fn margins_larger_than_area_report_empty_area() {
    let area = rect(0, 0, 10, 10);
    let opts = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
    };

    assert_eq!(
        compute_layout(LayoutId::Tall, area, &tiles_of(&[1]), &opts),
        Err(LayoutError::EmptyArea)
    );
}

#[test]
fn out_of_range_ratios_are_rejected_when_a_secondary_pane_exists() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2]);

    for layout in [
        LayoutId::Tall,
        LayoutId::TallRight,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::TwoPaneRight,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::WidescreenTall,
        LayoutId::WidescreenTallRight,
        LayoutId::ThreeColumnLeft,
        LayoutId::MiddleWide,
        LayoutId::ThreeColumnRight,
    ] {
        for ratio in [0.0, 1.0, f64::NAN, f64::INFINITY, -0.5, 1.5] {
            assert_eq!(
                compute_layout(layout, area, &tiles, &options(1, ratio)),
                Err(LayoutError::InvalidMainPaneRatio),
                "{layout:?} with ratio {ratio}"
            );
        }
    }
}

#[test]
fn one_by_one_area_with_a_secondary_pane_is_degenerate() {
    let area = rect(0, 0, 1, 1);
    let tiles = tiles_of(&[1, 2]);

    for layout in SPLIT_PANE_LAYOUTS {
        assert_eq!(
            compute_layout(layout, area, &tiles, &options(1, 0.5)),
            Err(LayoutError::DegenerateGeometry),
            "{layout:?}"
        );
    }
}

#[test]
fn width_below_two_with_a_secondary_pane_is_degenerate() {
    let area = rect(0, 0, 1, 800);
    let tiles = tiles_of(&[1, 2]);

    for layout in [LayoutId::Tall, LayoutId::TallRight] {
        assert_eq!(
            compute_layout(layout, area, &tiles, &options(1, 0.5)),
            Err(LayoutError::DegenerateGeometry),
            "{layout:?}"
        );
    }
}

#[test]
fn more_panes_than_pixels_is_degenerate() {
    let area = rect(0, 0, 1000, 2);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    assert_eq!(
        compute_layout(LayoutId::Tall, area, &tiles, &options(1, 0.5)),
        Err(LayoutError::DegenerateGeometry)
    );
}

#[test]
fn main_pane_count_above_window_count_is_clamped() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2]);

    let placements = place(LayoutId::Tall, area, &tiles, options(5, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 1000, 400),
            placement(2, 0, 400, 1000, 400),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn tall_right_secondary_panes_stay_non_overlapping_bottom_up() {
    let area = rect(0, 0, 1000, 801);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::TallRight, area, &tiles, options(1, 0.5));

    // The secondary panes stack bottom-up: the bottom edge of window j is
    // `y + h - round(h*j/s)`.
    // With h = 801 and s = 2 the first listed secondary keeps the 401 px pane.
    assert_eq!(
        placements,
        vec![
            placement(1, 500, 0, 500, 801),
            placement(2, 0, 400, 500, 401),
            placement(3, 0, 0, 500, 400),
        ]
    );
    assert_eq!(
        placements[1].frame.height() + placements[2].frame.height(),
        801
    );
    assert_eq!(
        placements[1].frame.intersection(placements[2].frame),
        None,
        "secondary panes must not overlap"
    );
    assert_inside(area, &placements);
}

#[test]
fn tall_right_multiple_main_panes_stack_top_down_with_secondary_bottom_up() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::TallRight, area, &tiles, options(2, 0.6));

    //:
    // Main panes stack top-down on the right (x = 400, width = 600).
    // Secondary panes stack bottom-up on the left (x = 0, width = 400).
    assert_eq!(
        placements,
        vec![
            placement(1, 400, 0, 600, 400),
            placement(2, 400, 400, 600, 400),
            placement(3, 0, 400, 400, 400),
            placement(4, 0, 0, 400, 400),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn two_pane_honors_main_pane_count() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::TwoPane, area, &tiles, options(3, 0.4));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 400, 800),
            placement(2, 0, 0, 400, 800),
            placement(3, 0, 0, 400, 800),
            placement(4, 400, 0, 600, 800),
        ]
    );
}

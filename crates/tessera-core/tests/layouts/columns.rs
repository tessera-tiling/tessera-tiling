// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::LayoutId;

use super::common::*;
use crate::layouts::geometry::tiles_of;
use crate::layouts::rects::rect;

#[test]
fn column_places_main_left_and_secondary_side_by_side() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Column, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 500, 800),
            placement(2, 500, 0, 250, 800),
            placement(3, 750, 0, 250, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn column_respects_main_pane_count() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::Column, area, &tiles, options(2, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 250, 800),
            placement(2, 250, 0, 250, 800),
            placement(3, 500, 0, 250, 800),
            placement(4, 750, 0, 250, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn row_places_main_on_top_and_secondary_stacked_below() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Row, area, &tiles, options(1, 0.5));

    // RowLayout keeps full-width windows and stacks the secondary pane
    // vertically.
    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 1000, 400),
            placement(2, 0, 400, 1000, 200),
            placement(3, 0, 600, 1000, 200),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn row_non_divisible_height_covers_exactly() {
    let area = rect(0, 0, 1000, 801);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::Row, area, &tiles, options(1, 0.5));

    // ratio_span_floor(801, 0.5) floors the main pane height:
    // main 400, secondary 401 split into 201 and 200.
    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 1000, 400),
            placement(2, 0, 400, 1000, 201),
            placement(3, 0, 601, 1000, 200),
        ]
    );
    assert_eq!(
        placements[0].frame.height() + placements[1].frame.height() + placements[2].frame.height(),
        801
    );
    assert_inside(area, &placements);
}

#[test]
fn row_floors_the_main_pane_height() {
    let area = rect(0, 0, 1000, 401);
    let tiles = tiles_of(&[1, 2]);

    let placements = place(LayoutId::Row, area, &tiles, options(1, 0.5));

    // Floors the main pane height
    // (`floor(screenFrame.height * mainPaneRatio)`) instead of rounding it
    // away from zero, so the main pane gets 200 and the secondary 201.
    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 1000, 200),
            placement(2, 0, 200, 1000, 201)
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn widescreen_tall_places_main_left_and_secondary_stacked_right() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::WidescreenTall, area, &tiles, options(1, 0.4));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 400, 800),
            placement(2, 400, 0, 600, 400),
            placement(3, 400, 400, 600, 400),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn widescreen_tall_secondary_panes_are_top_down_on_odd_heights() {
    let area = rect(0, 0, 1000, 801);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::WidescreenTall, area, &tiles, options(1, 0.5));

    // No bottom-up reversal: the taller secondary pane stays on top.
    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 500, 801),
            placement(2, 500, 0, 500, 401),
            placement(3, 500, 401, 500, 400),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn widescreen_tall_right_mirrors_the_main_column() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::WidescreenTallRight, area, &tiles, options(1, 0.4));

    assert_eq!(
        placements,
        vec![
            placement(1, 600, 0, 400, 800),
            placement(2, 0, 0, 600, 400),
            placement(3, 0, 400, 600, 400),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn widescreen_tall_multiple_main_panes_are_side_by_side_columns() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::WidescreenTall, area, &tiles, options(2, 0.6));

    //:
    // Main panes become full-height side-by-side columns on the left.
    // Secondary panes stack top-down on the right.
    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 300, 800),
            placement(2, 300, 0, 300, 800),
            placement(3, 600, 0, 400, 400),
            placement(4, 600, 400, 400, 400),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn widescreen_tall_multiple_main_panes_with_odd_width_partitions_leftover() {
    let area = rect(0, 0, 1001, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::WidescreenTall, area, &tiles, options(2, 0.5));

    // main_width = round(1001 * 0.5) = 501, partitioned into 251 + 250.
    // assigns round(501/2) = 251 to each main column (total 502),
    // overlapping secondary by 1px at x = 501. Tessera partitions cumulatively to
    // cover exactly 501px with 0 overlap.
    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 251, 800),
            placement(2, 251, 0, 250, 800),
            placement(3, 501, 0, 500, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn widescreen_tall_right_multiple_main_panes_mirrors_columns() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::WidescreenTallRight, area, &tiles, options(2, 0.6));

    // WidescreenTallLayoutRight:
    // Secondary column on the left (x = 0, width = 400), top-down.
    // Main columns on the right (x = 400, total width = 600), side-by-side.
    assert_eq!(
        placements,
        vec![
            placement(1, 400, 0, 300, 800),
            placement(2, 700, 0, 300, 800),
            placement(3, 0, 0, 400, 400),
            placement(4, 0, 400, 400, 400),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn three_column_left_places_main_secondary_and_tertiary() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::ThreeColumnLeft, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 500, 800),
            placement(2, 500, 0, 250, 400),
            placement(3, 500, 400, 250, 400),
            placement(4, 750, 0, 250, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn middle_wide_places_main_in_the_middle_column() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::MiddleWide, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 250, 0, 500, 800),
            placement(2, 0, 0, 250, 400),
            placement(3, 0, 400, 250, 400),
            placement(4, 750, 0, 250, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn three_column_right_places_main_on_the_right() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::ThreeColumnRight, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 500, 0, 500, 800),
            placement(2, 0, 0, 250, 400),
            placement(3, 0, 400, 250, 400),
            placement(4, 250, 0, 250, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn three_column_left_partitions_the_odd_leftover_pixel_and_covers_exactly() {
    let area = rect(0, 0, 1002, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::ThreeColumnLeft, area, &tiles, options(1, 0.5));

    // `ratio_span(1002, 0.5)` rounds the main pane to 501, leaving an odd
    // leftover of 501 pixels for the two non-main columns. Tessera splits
    // that leftover with cumulative boundaries (`divide`), so the odd pixel
    // lands on the first non-main column and the three columns cover the
    // area exactly: 501 + 251 + 250 = 1002.
    assert_eq!(
        placements,
        vec![
            placement(1, 0, 0, 501, 800),
            placement(2, 501, 0, 251, 800),
            placement(3, 752, 0, 250, 800),
        ]
    );
    assert_eq!(
        placements[0].frame.width() + placements[1].frame.width() + placements[2].frame.width(),
        1002
    );
    assert_inside(area, &placements);
}

#[test]
fn three_column_left_odd_leftover_stays_inside_the_area() {
    let area = rect(0, 0, 1002, 800);
    let tiles = tiles_of(&[1, 2, 3]);

    let placements = place(LayoutId::ThreeColumnLeft, area, &tiles, options(1, 0.5));

    let rightmost = placements
        .iter()
        .max_by_key(|placement| placement.frame.x())
        .expect("three-column must place the tertiary column");
    assert_eq!(
        rightmost.frame.x() + rightmost.frame.width() as i32,
        1002,
        "rightmost column must not overflow the work area"
    );
    assert_inside(area, &placements);
}

#[test]
fn three_column_left_with_two_windows_leaves_the_last_quarter_empty() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2]);

    let placements = place(LayoutId::ThreeColumnLeft, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![placement(1, 0, 0, 500, 800), placement(2, 500, 0, 250, 800)]
    );
    assert_inside(area, &placements);

    let right_quarter = rect(750, 0, 250, 800);
    for placement in &placements {
        assert_eq!(
            placement.frame.intersection(right_quarter),
            None,
            "{:?} must stay out of the unused right quarter",
            placement
        );
    }
}

#[test]
fn three_column_left_single_window_fills_the_area_and_ignores_ratio() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1]);

    let placements = place(LayoutId::ThreeColumnLeft, area, &tiles, options(1, 1.5));

    assert_eq!(placements, vec![placement(1, 0, 0, 1000, 800)]);
}

#[test]
fn four_column_left_places_all_four_panes() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4, 5]);

    let placements = place(LayoutId::FourColumnLeft, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 250, 0, 250, 800),
            placement(2, 500, 0, 250, 400),
            placement(3, 500, 400, 250, 400),
            placement(4, 0, 0, 250, 800),
            placement(5, 750, 0, 250, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn four_column_right_places_all_four_panes() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1, 2, 3, 4, 5]);

    let placements = place(LayoutId::FourColumnRight, area, &tiles, options(1, 0.5));

    assert_eq!(
        placements,
        vec![
            placement(1, 500, 0, 250, 800),
            placement(2, 250, 0, 250, 400),
            placement(3, 250, 400, 250, 400),
            placement(4, 750, 0, 250, 800),
            placement(5, 0, 0, 250, 800),
        ]
    );
    assert_inside(area, &placements);
}

#[test]
fn four_column_left_single_window_keeps_a_fixed_quarter_and_ignores_ratio() {
    let area = rect(0, 0, 1000, 800);
    let tiles = tiles_of(&[1]);

    let placements = place(LayoutId::FourColumnLeft, area, &tiles, options(1, 1.5));

    assert_eq!(placements, vec![placement(1, 250, 0, 250, 800)]);
}

#[test]
fn four_column_left_uses_round_quarter_widths_with_cumulative_edges() {
    // Edges are `round(i * width / 4)`, so the four columns tile the area.
    let area = rect(0, 0, 1001, 800);
    let tiles = tiles_of(&[1, 2, 3, 4]);

    let placements = place(LayoutId::FourColumnLeft, area, &tiles, options(1, 0.5));

    // cumulative edges `round(i * 1001 / 4)` are 0, 250, 501 and 751.
    assert_eq!(
        placements,
        vec![
            placement(1, 250, 0, 251, 800),
            placement(2, 501, 0, 250, 800),
            placement(3, 0, 0, 250, 800),
            placement(4, 751, 0, 250, 800),
        ]
    );
    assert_eq!(
        placements.iter().map(|p| p.frame.width()).sum::<u32>(),
        1001,
        "four cumulative quarters cover the whole area"
    );
    let rightmost = placements
        .iter()
        .max_by_key(|placement| placement.frame.x())
        .expect("four-column must place the rightmost column");
    assert_eq!(rightmost.frame.x() + rightmost.frame.width() as i32, 1001);
}

#[test]
fn four_column_cumulative_edges_cover_the_whole_area() {
    let tiles = tiles_of(&[1, 2, 3, 4]);

    // Each column starts at the cumulative edge of the previous one, so odd
    // widths neither leave a gap nor overflow.
    let placements = place(
        LayoutId::FourColumnLeft,
        rect(0, 0, 1001, 800),
        &tiles,
        options(1, 0.5),
    );
    assert_eq!(
        placements
            .iter()
            .map(|placement| (placement.frame.x() as u32, placement.frame.width()))
            .collect::<Vec<_>>(),
        vec![(250, 251), (501, 250), (0, 250), (751, 250)],
        "cumulative edges cover the odd pixel"
    );

    let placements = place(
        LayoutId::FourColumnLeft,
        rect(0, 0, 1002, 800),
        &tiles,
        options(1, 0.5),
    );
    assert_eq!(
        placements
            .iter()
            .map(|placement| (placement.frame.x() as u32, placement.frame.width()))
            .collect::<Vec<_>>(),
        vec![(251, 250), (501, 251), (0, 251), (752, 250)],
        "cumulative edges keep the four columns inside the work area"
    );
}

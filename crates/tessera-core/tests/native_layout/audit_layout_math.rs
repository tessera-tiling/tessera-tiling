// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of native layout geometry.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::bsp::BspTree;
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins, WindowId,
    WindowMinimumSize, WindowTile, compute_layout_with_bsp_tree, compute_layout_with_floors,
};
use tessera_core::model::{OutputId, Session};
use tessera_core::overflow::{LearnedMinimum, floors_fit, overflow_candidates};
use tessera_core::{Window, WorkspaceId};

use crate::native_layout::rects::rect;

fn right(frame: Rect) -> i64 {
    i64::from(frame.x()) + i64::from(frame.width())
}

fn bottom(frame: Rect) -> i64 {
    i64::from(frame.y()) + i64::from(frame.height())
}

/// Lays `count` windows out with one width floor per window.
fn place(
    layout: LayoutId,
    area: Rect,
    count: u64,
    main_pane_count: usize,
    margin: u32,
    floors: &[u32],
) -> Result<Vec<Placement>, LayoutError> {
    let tiles = (1..=count)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect::<Vec<_>>();
    compute_layout_with_floors(
        LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout,
            area,
            windows: &tiles,
            options: &LayoutOptions {
                main_pane_count,
                main_pane_ratio: 0.5,
                margins: Insets::default(),
            },
            frame_margins: WindowFrameMargins {
                enabled: margin > 0,
                smart: false,
                size: margin,
            },
            global_visible_window_count: tiles.len(),
            minimum_size: WindowMinimumSize::default(),
            smart_gaps: Default::default(),
            zoomed: false,

            ceiling_widths: &[],
            ceiling_heights: &[],
        },
        floors,
        &[],
    )
}

/// W1: `wide` keeps a column for every main pane, even without a window.
///
/// Amethyst fixed this upstream (d7b442fc65, `min(windows.count,
/// mainPaneCount)`); tall and every other paned layout already clamp.
#[test]
fn wide_gives_the_whole_width_to_fewer_windows_than_main_panes() {
    let area = rect(0, 0, 900, 600);

    let one = place(LayoutId::Wide, area, 1, 3, 0, &[]).expect("wide lays out");
    let two = place(LayoutId::Wide, area, 2, 3, 0, &[]).expect("wide lays out");

    assert_eq!(
        one.iter()
            .map(|placement| placement.frame)
            .collect::<Vec<_>>(),
        vec![rect(0, 0, 900, 600)]
    );
    assert_eq!(
        two.iter()
            .map(|placement| placement.frame)
            .collect::<Vec<_>>(),
        vec![rect(0, 0, 450, 600), rect(450, 0, 450, 600)]
    );
}

/// F4C: the four rounded quarters leave the area or leave a hole.
///
/// `round(1279 / 4) = 320`, so the last column ends at 13 + 1280 = 1293 while
/// the area ends at 1292; `round(1281 / 4) = 320` ends at 1293 and leaves the
/// last pixel column (1293..1294) uncovered.
#[test]
fn four_column_frames_stay_inside_the_area_and_cover_it() {
    for layout in [LayoutId::FourColumnLeft, LayoutId::FourColumnRight] {
        for width in [1279, 1281] {
            let area = rect(13, 7, width, 719);
            let placements = place(layout, area, 4, 1, 0, &[]).expect("four columns lay out");
            let last = placements
                .iter()
                .map(|placement| right(placement.frame))
                .max()
                .expect("four placements");
            assert_eq!(
                last,
                right(area),
                "{layout:?} on {area:?}: {:?}",
                placements
                    .iter()
                    .map(|placement| placement.frame)
                    .collect::<Vec<_>>()
            );
            assert!(
                placements
                    .iter()
                    .all(|placement| bottom(placement.frame) <= bottom(area))
            );
        }
    }
}

fn snapshot(id: u64, output: OutputId, workspace: u32) -> Window {
    Window::new(WindowId::new(id), output, WorkspaceId::new(workspace))
}

fn learn(state: &mut Session, id: u64, width: u32, height: u32) {
    state.record_learned_minimum(WindowId::new(id), LearnedMinimum { width, height });
}

fn frame_of(placements: &[Placement], id: u64) -> Rect {
    placements
        .iter()
        .find(|placement| placement.window == WindowId::new(id))
        .unwrap_or_else(|| panic!("window {id} must be placed: {placements:?}"))
        .frame
}

/// FH: a learned minimum height never reaches the layout.
///
/// The app learns the refused height (`tessera-app/src/overflow.rs:65`) but
/// only the width reached the layout, so a stacked window that cannot be
/// shorter than 500 px still got a 300 px slot and covered its neighbour.
/// The secondary column of `tall` has 900 px for three rows: 200 + 500 + 200.
#[test]
fn a_learned_minimum_height_reaches_the_stacked_layout() {
    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1600, 900));
    state.set_output_layout(output, LayoutId::Tall);
    for id in 1..=4 {
        let w = snapshot(id, output, 0);
        state.windows.insert(w.id(), w);
    }
    learn(&mut state, 3, 0, 500);

    let placements = state
        .placements_for_output(output)
        .expect("one 500 px window and two others fit in 900 px");

    let tall = frame_of(&placements, 3);
    assert!(
        tall.height() >= 500,
        "window 3 refuses to be shorter than 500 px but got {tall:?}, so it covers {:?}",
        frame_of(&placements, 4)
    );
    assert_eq!(frame_of(&placements, 2), rect(800, 0, 800, 200));
    assert_eq!(tall, rect(800, 200, 800, 500));
    assert_eq!(frame_of(&placements, 4), rect(800, 700, 800, 200));
}

/// FF: `floors_fit` adds up the widths of stacked windows.
///
/// Tall holds five 600 px windows in two columns (1200 px of 2560), but the
/// fit check adds all five widths and reports that they do not fit.
#[test]
fn floors_fit_counts_columns_not_every_window() {
    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(1080, 30, 2560, 1410));
    state.set_output_layout(output, LayoutId::Tall);
    for id in 1..=5 {
        let w = snapshot(id, output, 0);
        state.windows.insert(w.id(), w);
        learn(&mut state, id, 600, 0);
    }
    let placements = state
        .placements_for_output(output)
        .expect("tall holds the floors");
    assert!(
        placements
            .iter()
            .all(|placement| placement.frame.width() >= 600)
    );

    assert!(
        floors_fit(&state, output),
        "the layout holds every floor, yet floors_fit says it does not"
    );
}

/// FF: `floors_fit` counts the windows of the other workspaces.
///
/// Only window 1 tiles on the active workspace; window 2 lives on workspace 1
/// of the same output and takes no slot here.
#[test]
fn floors_fit_ignores_windows_of_other_workspaces() {
    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1280, 800));
    state.set_output_layout(output, LayoutId::Tall);
    let w1 = snapshot(1, output, 0);
    let w2 = snapshot(2, output, 1);
    state.windows.insert(w1.id(), w1);
    state.windows.insert(w2.id(), w2);
    learn(&mut state, 1, 700, 0);
    learn(&mut state, 2, 700, 0);
    let placements = state
        .placements_for_output(output)
        .expect("one 700 px window fits 1280 px");
    assert_eq!(placements.len(), 1);

    assert!(
        floors_fit(&state, output),
        "window 2 is on another workspace, yet its 700 px count against this one"
    );
}

/// FF: `overflow_candidates` offers an output less room than its layout has.
///
/// Output 1 tiles three 700 px windows in tall: main 700 and one stacked
/// secondary column of 700, so a fourth 700 px window still fits 1920 px. The
/// candidate list adds the three widths and offers 0 px instead.
#[test]
fn overflow_candidates_offer_the_room_the_layout_has() {
    let source = OutputId::new(0);
    let other = OutputId::new(1);
    let mut state = Session::default();
    state.set_work_area(source, rect(0, 0, 1080, 1890));
    state.set_work_area(other, rect(1080, 0, 1920, 1080));
    state.set_output_layout(source, LayoutId::Tall);
    let w1 = snapshot(1, source, 0);
    state.windows.insert(w1.id(), w1);
    learn(&mut state, 1, 700, 0);
    for id in 2..=4 {
        let w = snapshot(id, other, 0);
        state.windows.insert(w.id(), w);
        learn(&mut state, id, 700, 0);
    }
    let mut moved = state.clone();
    moved
        .move_window_to_output(WindowId::new(1), other)
        .expect("the output exists");
    let there = moved
        .placements_for_output(other)
        .expect("the other output holds the window");
    assert!(frame_of(&there, 1).width() >= 700);

    let offered = overflow_candidates(&state, source);
    assert!(
        offered
            .iter()
            .any(|(output, width)| *output == other && *width >= 700),
        "the other output holds a 700 px window in its layout, yet offers {offered:?}"
    );
}

fn contains(outer: Rect, inner: Rect) -> bool {
    outer.intersection(inner) == Some(inner)
}

/// FB: BSP ignores a learned width floor on one leaf and overlaps its neighbors.
///
/// Field report: 2560x1410 area, 10 px gaps, four windows. The third one
/// (Firefox) refuses to go below 638 px. The area has the room, so the floor
/// must hold and no two frames may overlap.
#[test]
fn bsp_gives_a_learned_floor_the_room_the_area_has() {
    let area = rect(1080, 30, 2560, 1410);
    let placements = place(LayoutId::Bsp, area, 4, 1, 10, &[0, 0, 638, 0])
        .expect("2560 px of width hold a 638 px window");

    assert_fb_frames(area, &placements);
}

/// The FB contract: four frames, the third at least 638 px wide, all inside
/// the area and pairwise disjoint.
fn assert_fb_frames(area: Rect, placements: &[Placement]) {
    assert_floors_hold(area, placements, &[0, 0, 638, 0]);
}

/// One frame per floor, each at least as wide as its floor, all inside the
/// area and pairwise disjoint.
fn assert_floors_hold(area: Rect, placements: &[Placement], floors: &[u32]) {
    assert_eq!(placements.len(), floors.len(), "{placements:?}");
    for (placement, floor) in placements.iter().zip(floors) {
        assert!(
            placement.frame.width() >= *floor,
            "{placement:?} is narrower than {floor} px"
        );
    }
    for (index, first) in placements.iter().enumerate() {
        assert!(contains(area, first.frame), "{first:?} leaves {area:?}");
        for second in &placements[index + 1..] {
            assert!(
                first.frame.intersection(second.frame).is_none(),
                "{first:?} overlaps {second:?}"
            );
        }
    }
}

/// [`place`] through a BSP tree, the production path, which keeps the splits
/// of the stored tree instead of rebuilding the cascade.
fn place_in_tree(
    area: Rect,
    count: u64,
    margin: u32,
    floors: &[u32],
) -> Result<Vec<Placement>, LayoutError> {
    let mut tree = BspTree::new();
    for id in 1..=count {
        assert!(tree.insert(WindowId::new(id)));
    }
    let tiles: Vec<WindowTile> = tree
        .windows()
        .into_iter()
        .map(|window| WindowTile { window })
        .collect();
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    };
    compute_layout_with_bsp_tree(
        LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout: LayoutId::Bsp,
            area,
            windows: &tiles,
            options: &options,
            frame_margins: WindowFrameMargins {
                enabled: margin > 0,
                smart: false,
                size: margin,
            },
            global_visible_window_count: tiles.len(),
            minimum_size: WindowMinimumSize::default(),
            smart_gaps: Default::default(),
            zoomed: false,

            ceiling_widths: &[],
            ceiling_heights: &[],
        },
        &tree,
        floors,
        &[],
    )
}

/// FB, production path: `LayoutId::Bsp` is laid out through the tree, not the
/// cascade, so the live output must honour the same learned floor.
#[test]
fn bsp_tree_gives_a_learned_floor_the_room_the_area_has() {
    let area = rect(1080, 30, 2560, 1410);
    let placements =
        place_in_tree(area, 4, 10, &[0, 0, 638, 0]).expect("2560 px of width hold a 638 px window");
    assert_fb_frames(area, &placements);
}

/// A half that is split the same way again needs the sum of its floors.
///
/// 3000x600, three windows, the last two refusing to go below 900 px: 1800 px
/// of floors in 3000 px of width. The first split gives 1500/1500, which meets
/// the 900 px the half needs if its windows stack, but the 1500x600 half is
/// still landscape, so its two windows sit side by side and need 1800 px.
#[test]
fn bsp_cascade_gives_a_half_that_splits_again_the_sum_of_its_floors() {
    let area = rect(0, 0, 3000, 600);
    let floors = [0, 900, 900];
    let placements = place(LayoutId::Bsp, area, 3, 1, 0, &floors)
        .expect("1800 px of floors fit 3000 px of width");
    assert_floors_hold(area, &placements, &floors);
}

/// The tree projects the same split.
#[test]
fn bsp_tree_gives_a_half_that_splits_again_the_sum_of_its_floors() {
    let area = rect(0, 0, 3000, 600);
    let floors = [0, 900, 900];
    let placements =
        place_in_tree(area, 3, 0, &floors).expect("1800 px of floors fit 3000 px of width");
    assert_floors_hold(area, &placements, &floors);
}

/// A floor that fits the height: 3440x1440, three windows, the last two
/// refusing to go below 1000 px. The first split gives 1720/1720 and the
/// 1720x1440 half is just landscape, so its windows need 2000 px side by
/// side, although 1000 px would do if the half were not.
#[test]
fn bsp_gives_a_half_that_is_barely_landscape_the_sum_of_its_floors() {
    let area = rect(0, 0, 3440, 1440);
    let floors = [0, 1000, 1000];
    let cascade = place(LayoutId::Bsp, area, 3, 1, 0, &floors)
        .expect("2000 px of floors fit 3440 px of width");
    assert_floors_hold(area, &cascade, &floors);
    let tree = place_in_tree(area, 3, 0, &floors).expect("2000 px of floors fit 3440 px of width");
    assert_floors_hold(area, &tree, &floors);
}

/// The layout stays unchanged when the largest floor fits: 1800x1000
/// splits 900/900, and the 900x1000 half stacks its two windows, each 900 px
/// wide, which meets 700 px without making the half wider.
#[test]
fn bsp_keeps_a_stacked_half_when_the_largest_floor_fits() {
    let area = rect(0, 0, 1800, 1000);
    let floors = [0, 700, 700];
    let expected = vec![
        rect(0, 0, 900, 1000),
        rect(900, 0, 900, 500),
        rect(900, 500, 900, 500),
    ];
    let frames = |placements: Vec<Placement>| -> Vec<Rect> {
        placements
            .into_iter()
            .map(|placement| placement.frame)
            .collect()
    };
    assert_eq!(
        frames(place(LayoutId::Bsp, area, 3, 1, 0, &floors).expect("the floors fit")),
        expected,
        "cascade"
    );
    assert_eq!(
        frames(place_in_tree(area, 3, 0, &floors).expect("the floors fit")),
        expected,
        "tree"
    );
}

/// Scale 3/2 with every rotation keeps shared edges shared, tiles the whole
/// rotated output, and round-trips each edge within 1 physical pixel.
#[test]
fn fractional_scale_and_rotation_keep_edges_shared_and_within_one_pixel() {
    use tessera_core::geometry::{CoordinateSpace, RationalScale, Rotation};

    let output = rect(0, 0, 1920, 1080);
    let scale = RationalScale::new(3, 2).expect("3/2 is a valid scale");
    // Logical 1280x720; the odd edges 427 and 853 land on x.5 physical pixels.
    let tiles = [
        rect(0, 0, 427, 720),
        rect(427, 0, 426, 360),
        rect(427, 360, 426, 360),
        rect(853, 0, 427, 720),
    ];

    for rotation in [
        Rotation::Normal,
        Rotation::Rotate90,
        Rotation::Rotate180,
        Rotation::Rotate270,
    ] {
        let space = CoordinateSpace::from_output(output, scale, rotation);
        let (bound_w, bound_h) = rotation.transform_dimensions(1920, 1080);
        let locals = tiles
            .iter()
            .map(|tile| space.to_local_rect(*tile).expect("tile converts"))
            .collect::<Vec<_>>();

        // Exact cover of the rotated output: inside bounds, no overlap, full area.
        let mut area = 0_u64;
        for (index, local) in locals.iter().enumerate() {
            assert!(
                local.x() >= 0
                    && local.y() >= 0
                    && right(*local) <= i64::from(bound_w)
                    && bottom(*local) <= i64::from(bound_h),
                "{rotation:?}: tile {index} {local:?} leaves {bound_w}x{bound_h}"
            );
            area += u64::from(local.width()) * u64::from(local.height());
            for other in &locals[index + 1..] {
                let overlap = i64::from(local.x()).max(i64::from(other.x()))
                    < right(*local).min(right(*other))
                    && i64::from(local.y()).max(i64::from(other.y()))
                        < bottom(*local).min(bottom(*other));
                assert!(!overlap, "{rotation:?}: {local:?} overlaps {other:?}");
            }
        }
        assert_eq!(
            area,
            u64::from(bound_w) * u64::from(bound_h),
            "{rotation:?}: tiles must cover the rotated output with no gap"
        );

        // Round trip: every edge within 1 px (logical units) of the original.
        for (tile, local) in tiles.iter().zip(&locals) {
            let back = space.to_global_rect(*local).expect("tile converts back");
            for (name, got, want) in [
                ("left", i64::from(back.x()), i64::from(tile.x())),
                ("top", i64::from(back.y()), i64::from(tile.y())),
                ("right", right(back), right(*tile)),
                ("bottom", bottom(back), bottom(*tile)),
            ] {
                assert!(
                    (got - want).abs() <= 1,
                    "{rotation:?}: {name} edge {got} vs {want} for {tile:?} -> {local:?} -> {back:?}"
                );
            }
        }
    }
}

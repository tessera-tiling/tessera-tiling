// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavior tests for windows that do not fit the slot they got.
//!
//! The window manager can refuse to shrink a window below its real minimum
//! size. The core learns that minimum and uses it as a floor for the affected
//! column, so the window never overlaps its neighbour.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::apply_floors;
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins, WindowId,
    WindowMinimumSize, WindowTile, compute_layout_with_floors,
};
use tessera_core::model::Session;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::overflow::{LearnedMinimum, floors_fit, holds_another};

use crate::overflow::geometry::tiles_of;
use crate::overflow::rects::rect;
use crate::overflow::windows::window_on;

fn options(count: usize, ratio: f64) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: count,
        main_pane_ratio: ratio,
        margins: Insets::default(),
    }
}

/// Computes placements with one width floor per window, in window order.
fn place_with_floors(
    layout: LayoutId,
    area: Rect,
    tiles: &[WindowTile],
    opts: LayoutOptions,
    floors: &[u32],
) -> Result<Vec<Placement>, LayoutError> {
    compute_layout_with_floors(
        LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout,
            area,
            windows: tiles,
            options: &opts,
            frame_margins: WindowFrameMargins::default(),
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

/// Asserts that no two frames overlap and that every floor is respected.
///
/// Two frames overlap only when they intersect on both axes, so windows that
/// share a column but sit on different rows are not flagged.
fn assert_no_overlap(placements: &[Placement], floors: &[u32]) {
    for (index, left) in placements.iter().enumerate() {
        for right in &placements[index + 1..] {
            let left_x2 = left.frame.x() + i32::try_from(left.frame.width()).expect("width fits");
            let right_x2 =
                right.frame.x() + i32::try_from(right.frame.width()).expect("width fits");
            let left_y2 = left.frame.y() + i32::try_from(left.frame.height()).expect("height fits");
            let right_y2 =
                right.frame.y() + i32::try_from(right.frame.height()).expect("height fits");
            let overlap = left.frame.x() < right_x2
                && right.frame.x() < left_x2
                && left.frame.y() < right_y2
                && right.frame.y() < left_y2;
            assert!(
                !overlap,
                "frames must not overlap: {:?} and {:?}",
                left.frame, right.frame
            );
        }
    }

    // The floors are indexed by window order, and the placements preserve it.
    for (placement, floor) in placements.iter().zip(floors.iter().copied()) {
        assert!(
            placement.frame.width() >= floor,
            "window {:?} must be at least {floor} wide, got {}",
            placement.window,
            placement.frame.width()
        );
    }
}

#[test]
fn three_column_right_gives_a_window_its_learned_floor() {
    let area = rect(0, 0, 1280, 800);
    let tiles = tiles_of(&[1, 2, 3]);
    // Window 2 sits in the secondary column, which is narrower than its floor.
    let floors = [0, 638, 0];

    let placements = place_with_floors(
        LayoutId::ThreeColumnRight,
        area,
        &tiles,
        options(1, 0.5),
        &floors,
    )
    .expect("the learned floor must fit the area");

    let floored = placements
        .iter()
        .find(|placement| placement.window == WindowId::new(2))
        .expect("window 2 must be placed");
    assert!(
        floored.frame.width() >= 638,
        "the floored column must be at least 638 wide, got {}",
        floored.frame.width()
    );

    // The other columns share what is left, and no window overlaps its
    // neighbour: the right edge of a frame is at most the left edge of the
    // next one.
    let mut sorted: Vec<&Placement> = placements.iter().collect();
    sorted.sort_by_key(|placement| placement.frame.x());
    for pair in sorted.windows(2) {
        let left = pair[0].frame;
        let right = pair[1].frame;
        assert!(
            left.x() + i32::try_from(left.width()).expect("width fits in i32") <= right.x(),
            "frames must not overlap: {left:?} then {right:?}"
        );
    }

    // The columns still cover the whole area.
    let total: u32 = placements
        .iter()
        .map(|placement| placement.frame.width())
        .sum();
    assert_eq!(total, 1280, "the columns must still cover the area");
}

#[test]
fn every_column_layout_gives_the_window_its_floor_without_overlapping() {
    let area = rect(0, 0, 1280, 800);
    let cases: &[(LayoutId, &[u64], &[u32])] = &[
        (LayoutId::MiddleWide, &[1, 2, 3, 4], &[0, 700, 0, 0]),
        (LayoutId::ThreeColumnLeft, &[1, 2, 3, 4], &[900, 0, 0, 0]),
        (LayoutId::ThreeColumnRight, &[1, 2, 3], &[0, 638, 0]),
        (LayoutId::FourColumnLeft, &[1, 2, 3, 4], &[0, 0, 500, 0]),
        (LayoutId::FourColumnRight, &[1, 2, 3, 4], &[0, 600, 0, 0]),
        (LayoutId::TwoPane, &[1, 2], &[0, 800]),
        (LayoutId::TwoPaneRight, &[1, 2], &[900, 0]),
        (LayoutId::Column, &[1, 2, 3], &[600, 0, 0]),
    ];

    for (layout, ids, floors) in cases {
        let placements = place_with_floors(*layout, area, &tiles_of(ids), options(1, 0.5), floors)
            .unwrap_or_else(|error| panic!("{layout:?} must fit the floors: {error:?}"));

        assert_no_overlap(&placements, floors);
    }
}

#[test]
fn four_column_floors_follow_the_column_that_holds_the_window() {
    // Five windows bill the quotas [1, 2, 1, 1]: window 2 shares the second
    // non-main column with window 3. Its floor belongs to that column, not to
    // the main column, and the other columns have the slack to give it.
    let area = rect(0, 0, 2000, 1000);
    for layout in [LayoutId::FourColumnLeft, LayoutId::FourColumnRight] {
        let floors = [0, 700, 0, 0, 0];
        let placements = place_with_floors(
            layout,
            area,
            &tiles_of(&[1, 2, 3, 4, 5]),
            options(1, 0.5),
            &floors,
        )
        .unwrap_or_else(|error| panic!("{layout:?} must fit the floors: {error:?}"));

        assert_no_overlap(&placements, &floors);
        assert_eq!(placements[1].frame.x(), placements[2].frame.x());
        assert!(
            placements[2].frame.width() >= 700,
            "{layout:?} shared column"
        );
        // The main column gives slack instead of growing to the floor.
        assert!(placements[0].frame.width() < 500, "{layout:?} main column");
    }
}

#[test]
fn widescreen_tall_floors_borrow_space_across_main_and_secondary_columns() {
    let area = rect(0, 0, 1280, 800);
    let cases: &[(LayoutId, &[u64], &[u32])] = &[
        // The secondary column (640) is narrower than its window's floor.
        (LayoutId::WidescreenTall, &[1, 2, 3], &[0, 0, 800]),
        (LayoutId::WidescreenTallRight, &[1, 2, 3], &[0, 800, 0]),
        // The main column (640) is narrower than its window's floor.
        (LayoutId::WidescreenTall, &[1, 2], &[900, 0]),
        (LayoutId::WidescreenTallRight, &[1, 2], &[900, 0]),
    ];

    for (layout, ids, floors) in cases {
        let placements = place_with_floors(*layout, area, &tiles_of(ids), options(1, 0.5), floors)
            .unwrap_or_else(|error| panic!("{layout:?} must fit the floors: {error:?}"));

        assert_no_overlap(&placements, floors);
        let left = placements.iter().map(|p| p.frame.x()).min().unwrap();
        let right = placements
            .iter()
            .map(|p| p.frame.x() + p.frame.width() as i32)
            .max()
            .unwrap();
        assert_eq!((left, right), (0, 1280), "{layout:?} must cover the area");
    }
}

#[test]
fn a_floor_that_cannot_fit_fails_instead_of_overlapping() {
    let area = rect(0, 0, 1280, 800);

    assert!(matches!(
        place_with_floors(
            LayoutId::ThreeColumnRight,
            area,
            &tiles_of(&[1, 2, 3]),
            options(1, 0.5),
            &[0, 0, 9999],
        ),
        Err(error) if error.is_floor_refusal()
    ));
}

#[test]
fn apply_floors_reclaims_space_from_columns_with_slack() {
    let mut columns = [400_u32, 400, 400];

    apply_floors(&mut columns, &[0, 600, 0]).expect("the floors fit");

    // The floored column grew by 200, which the other two columns gave up.
    assert_eq!(columns[1], 600);
    assert_eq!(columns[0] + columns[2], 600);
    assert_eq!(columns.iter().sum::<u32>(), 1200);
}

#[test]
fn apply_floors_fails_when_the_floors_exceed_the_area() {
    let mut columns = [400_u32, 400];

    assert_eq!(
        apply_floors(&mut columns, &[500, 500]),
        Err(LayoutError::FloorsExceedArea)
    );
}

#[test]
fn a_learned_minimum_is_unknown_until_it_is_recorded() {
    let mut state = Session::default();
    let window = WindowId::new(7);
    let w = window_on(7, OutputId::new(0), WorkspaceId::new(0));
    state.windows.insert(w.id(), w);

    assert!(state.learned_minimum(window).is_none());

    state.record_learned_minimum(
        window,
        LearnedMinimum {
            width: 638,
            height: 0,
        },
    );

    assert_eq!(
        state.learned_minimum(window),
        Some(LearnedMinimum {
            width: 638,
            height: 0
        })
    );
}

#[test]
fn the_state_applies_the_learned_minimum_to_the_column_it_occupies() {
    let output = tessera_core::model::OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1280, 800));
    state.set_output_layout(output, LayoutId::ThreeColumnRight);
    for id in [1_u64, 2, 3] {
        let w = window_on(id, output, WorkspaceId::new(0));
        state.windows.insert(w.id(), w);
    }
    state.record_learned_minimum(
        WindowId::new(2),
        LearnedMinimum {
            width: 638,
            height: 0,
        },
    );

    let placements = state
        .placements_for_output(output)
        .expect("the learned floor fits the area");

    let floored = placements
        .iter()
        .find(|placement| placement.window == WindowId::new(2))
        .expect("window 2 must be placed");
    assert!(
        floored.frame.width() >= 638,
        "the floored column must be at least 638 wide, got {}",
        floored.frame.width()
    );
}

/// Records a learned width for `id` on the state's window list.
fn learn_width(state: &mut Session, id: u64, output: OutputId, width: u32) {
    let w = window_on(id, output, WorkspaceId::new(0));
    state.windows.insert(w.id(), w);
    state.record_learned_minimum(WindowId::new(id), LearnedMinimum { width, height: 0 });
}

#[test]
fn learned_widths_fit_while_they_stay_within_the_area() {
    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1280, 800));
    learn_width(&mut state, 1, output, 638);
    learn_width(&mut state, 2, output, 600);

    assert!(floors_fit(&state, output), "638 + 600 fits in 1280");

    // Windows stacked in one column share its floor (the widest of them), so a third
    // window only breaks the fit when its own column exceeds the room left beside 638.
    learn_width(&mut state, 3, output, 700);
    assert!(
        !floors_fit(&state, output),
        "638 + a 700 column does not fit in 1280"
    );
}

#[test]
fn windows_that_do_not_tile_do_not_count_toward_the_fit() {
    let output = OutputId::new(0);
    let other = OutputId::new(1);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1280, 800));
    state.set_work_area(other, rect(1280, 0, 1920, 1080));
    learn_width(&mut state, 1, other, 5000);
    learn_width(&mut state, 2, output, 1300);
    state
        .window_mut(WindowId::new(2))
        .expect("window 2 exists")
        .model
        .set_user_float(true);

    assert!(floors_fit(&state, output));
}

#[test]
fn an_output_without_a_work_area_always_fits() {
    let state = Session::default();

    assert!(floors_fit(&state, OutputId::new(9)));
}

fn width(width: u32) -> LearnedMinimum {
    LearnedMinimum { width, height: 0 }
}

#[test]
fn another_output_holds_a_window_next_to_its_learned_widths() {
    let source = OutputId::new(0);
    let other = OutputId::new(1);
    let mut state = Session::default();
    state.set_work_area(source, rect(0, 0, 1280, 800));
    state.set_work_area(other, rect(1280, 0, 1920, 1080));
    learn_width(&mut state, 1, other, 500);

    assert!(holds_another(&state, other, width(1420)));
    assert!(!holds_another(&state, other, width(1421)));
}

#[test]
fn a_full_output_holds_no_other_window() {
    let source = OutputId::new(0);
    let other = OutputId::new(1);
    let mut state = Session::default();
    state.set_work_area(source, rect(0, 0, 1280, 800));
    state.set_work_area(other, rect(1280, 0, 800, 600));
    learn_width(&mut state, 1, other, 1000);

    assert!(!holds_another(&state, other, width(1)));
}

/// An output whose layout cannot run at all offers no room: its placements keep
/// failing, so a window moved there would never be tiled. Here the padding is
/// wider than the work area (`EmptyArea`), which is no fit, not a free pass.
#[test]
fn an_output_whose_layout_cannot_run_holds_no_window() {
    let source = OutputId::new(0);
    let other = OutputId::new(1);
    let mut state = Session::default();
    state.set_work_area(source, rect(0, 0, 1280, 800));
    state.set_work_area(other, rect(1280, 0, 300, 600));
    state.update_policy(|policy| {
        policy.screen_padding.insets = Insets {
            top: 0,
            right: 400,
            bottom: 0,
            left: 400,
        };
    });

    assert!(!holds_another(&state, other, width(1)));
}

mod drain {
    use tessera_core::layout::WindowId;
    use tessera_core::model::OutputId;
    use tessera_core::overflow::{
        OverflowAction, OverflowDrain, OverflowPolicy, resolve_for_window,
    };

    fn id(raw: u64) -> WindowId {
        WindowId::new(raw)
    }

    #[test]
    fn a_refusal_schedules_one_retile_until_the_frame_is_applied() {
        let mut drain = OverflowDrain::default();
        assert!(drain.schedule(id(4)));
        assert!(!drain.schedule(id(4)), "no double retile for one window");
        drain.frame_applied(id(4));
        assert!(drain.schedule(id(4)));
    }

    #[test]
    fn a_handled_window_is_left_alone_until_the_next_drain() {
        let mut drain = OverflowDrain::default();
        drain.handle(id(4));
        assert!(drain.is_handled(id(4)));
        assert!(
            !drain.schedule(id(4)),
            "handling schedules the settling retile"
        );

        drain.start_drain();
        assert!(!drain.is_handled(id(4)));
        assert!(
            !drain.schedule(id(4)),
            "the pending retile outlives a drain"
        );
    }

    #[test]
    fn retiles_are_counted_and_gone_windows_forgotten() {
        let mut drain = OverflowDrain::default();
        drain.record_retile();
        drain.record_retile();
        assert_eq!(drain.retiles(), 2);

        drain.schedule(id(1));
        drain.schedule(id(2));
        drain.retain(|window| window == id(2));
        assert!(drain.schedule(id(1)));
        assert!(!drain.schedule(id(2)));
        assert_eq!(drain.retiles(), 2);
    }

    /// Window 1 (`width` x `height`) shares output 0 with window 2, which leaves no room.
    fn crowded(width: u32, height: u32) -> tessera_core::Session {
        use crate::overflow::rects::rect;
        let mut state = tessera_core::Session::default();
        for (output, area) in [
            (0, rect(0, 0, 1000, 800)),
            (1, rect(1000, 0, 800, 1080)),
            (2, rect(1800, 0, 1280, 600)),
            (3, rect(3080, 0, 1920, 1080)),
        ] {
            let output = OutputId::new(output);
            state.set_work_area(output, area);
            state.set_output_layout(output, tessera_core::layout::LayoutId::Tall);
        }
        for (id, minimum) in [(1, (width, height)), (2, (900, 0))] {
            let (output, workspace) = (OutputId::new(0), tessera_core::WorkspaceId::new(0));
            let window =
                tessera_core::observed::Window::new(super::WindowId::new(id), output, workspace);
            state.windows.insert(window.id(), window);
            state.record_learned_minimum(
                super::WindowId::new(id),
                tessera_core::overflow::LearnedMinimum {
                    width: minimum.0,
                    height: minimum.1,
                },
            );
        }
        state
    }

    #[test]
    fn move_to_output_picks_the_first_output_that_holds_the_window_in_both_dimensions() {
        let to = |raw| OverflowAction::MoveToOutput(OutputId::new(raw));
        for (width, height, action) in [
            (700, 0, to(1)),
            (1280, 0, to(2)),
            (1280, 700, to(3)),
            (700, 1100, OverflowAction::Float),
            (4000, 0, OverflowAction::Float),
        ] {
            let state = crowded(width, height);
            let resolved = resolve_for_window(&state, id(1), OverflowPolicy::MoveToOutput);
            assert_eq!(resolved, action, "{width}x{height}");
        }
    }

    #[test]
    fn the_other_policies_resolve_without_another_output() {
        let state = crowded(700, 0);
        for (policy, action) in [
            (OverflowPolicy::Float, OverflowAction::Float),
            (OverflowPolicy::Minimize, OverflowAction::Minimize),
            (OverflowPolicy::ShrinkNeighbors, OverflowAction::Float),
        ] {
            assert_eq!(resolve_for_window(&state, id(1), policy), action);
        }
    }

    #[test]
    fn an_unknown_window_is_retiled() {
        let state = tessera_core::Session::default();
        assert_eq!(
            resolve_for_window(&state, id(1), OverflowPolicy::Float),
            OverflowAction::Retile
        );
    }
}

mod budget_refill {
    use tessera_core::layout::WindowId;
    use tessera_core::overflow::OverflowDrain;

    use crate::overflow::rects::rect;

    #[test]
    fn a_refused_window_gets_the_overflow_policy_again_after_budget_refill() {
        let window = WindowId::new(4);
        let frame = rect(0, 0, 400, 300);
        let mut drain = OverflowDrain::default();
        drain.observe_budget(window, frame, Some(7));
        assert!(drain.schedule(window));

        drain.observe_budget(window, frame, Some(7));
        assert!(
            !drain.schedule(window),
            "same budget keeps the pending retile"
        );

        drain.observe_budget(window, frame, Some(8));
        assert!(
            drain.schedule(window),
            "a refilled budget expires the pending retile"
        );

        let other = rect(0, 0, 500, 300);
        drain.observe_budget(window, other, Some(9));
        assert!(
            !drain.schedule(window),
            "a different frame order is not a refill"
        );
    }
}

#[test]
fn an_overflow_window_is_readmitted_when_area_grows_enough_for_its_floor() {
    use tessera_core::overflow::{OverflowPolicy, readmit};

    let output = OutputId::new(0);
    let window = WindowId::new(1);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 800, 800));
    learn_width(&mut state, 1, output, 900);
    state
        .window_mut(window)
        .unwrap()
        .model
        .set_overflow_float(Some(Default::default()));

    assert!(readmit(&mut state, output, OverflowPolicy::ShrinkNeighbors).is_empty());
    assert!(state.window(window).unwrap().is_floating());

    state.set_work_area(output, rect(0, 0, 1000, 800));
    assert_eq!(
        readmit(&mut state, output, OverflowPolicy::ShrinkNeighbors),
        vec![window]
    );
    assert!(!state.window(window).unwrap().is_floating());
}

#[test]
fn a_manually_floated_window_is_not_readmitted_from_overflow() {
    use tessera_core::overflow::{OverflowPolicy, readmit};

    let output = OutputId::new(0);
    let window = WindowId::new(1);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1000, 800));
    learn_width(&mut state, 1, output, 900);
    let model = &mut state.window_mut(window).unwrap().model;
    model.set_overflow_float(Some(Default::default()));
    model.set_user_float(true);

    assert!(readmit(&mut state, output, OverflowPolicy::ShrinkNeighbors).is_empty());
    assert!(state.window(window).unwrap().is_floating());
}

/// Windows 1.. on `output`, each `width` wide at least, all waiting for space, in the tiling
/// order of `ids`.
fn waiting(state: &mut Session, output: OutputId, ids: &[u64], width: u32) {
    for id in ids {
        learn_width(state, *id, output, width);
        let window = state.window_mut(WindowId::new(*id)).unwrap();
        window.model.set_overflow_float(Some(Default::default()));
    }
    let area = state
        .areas
        .entry((WorkspaceId::new(0), output))
        .or_default();
    area.rank = ids.iter().copied().map(WindowId::new).collect();
}

#[test]
fn waiting_windows_are_readmitted_in_tiling_order_each_alone() {
    use tessera_core::overflow::{OverflowPolicy, readmit};

    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1000, 800));
    waiting(&mut state, output, &[3, 2, 1], 600);
    state.record_learned_minimum(
        WindowId::new(3),
        LearnedMinimum {
            width: 1100,
            height: 0,
        },
    );

    assert_eq!(
        readmit(&mut state, output, OverflowPolicy::ShrinkNeighbors),
        vec![WindowId::new(2)],
        "3 never fits and stops nobody, 2 takes the place, 1 finds none"
    );
}

#[test]
fn a_window_that_a_rule_floats_is_not_readmitted() {
    use tessera_core::overflow::{OverflowPolicy, readmit};

    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1000, 800));
    waiting(&mut state, output, &[1], 600);
    let window = state.window_mut(WindowId::new(1)).unwrap();
    window
        .model
        .set_rule_float(tessera_core::rules::FloatReason::ConfiguredFloating);

    assert!(readmit(&mut state, output, OverflowPolicy::ShrinkNeighbors).is_empty());
}

#[test]
fn a_refused_slot_is_offered_again_only_when_it_is_larger() {
    use tessera_core::observed::{FloatCause, OverflowFloat};
    use tessera_core::overflow::{OverflowPolicy, readmit};

    let output = OutputId::new(0);
    let window = WindowId::new(1);
    let refused = LearnedMinimum {
        width: 1000,
        height: 800,
    };
    for (area, returns) in [
        (rect(0, 0, 1000, 800), false),
        (rect(0, 0, 900, 700), false),
        (rect(0, 0, 1001, 700), true),
        (rect(0, 0, 900, 801), true),
    ] {
        let mut state = Session::default();
        state.set_work_area(output, area);
        state
            .windows
            .insert(window, window_on(1, output, WorkspaceId::new(0)));
        let model = &mut state.window_mut(window).unwrap().model;
        model.set_overflow_float(Some(OverflowFloat { refused }));

        let readmitted = readmit(&mut state, output, OverflowPolicy::Float);
        assert_eq!(!readmitted.is_empty(), returns, "{area:?}");
        let left = (!returns).then_some(FloatCause::Overflow(OverflowFloat { refused }));
        let cause = state.window(window).unwrap().float_cause();
        assert_eq!(cause, left, "{area:?}");
    }
}

#[test]
fn only_the_policy_move_to_output_offers_a_place_on_another_output() {
    use tessera_core::overflow::{OverflowPolicy, readmit};

    let (full, free) = (OutputId::new(0), OutputId::new(1));
    let window = WindowId::new(1);
    let mut state = Session::default();
    state.set_work_area(full, rect(0, 0, 500, 800));
    state.set_work_area(free, rect(500, 0, 1000, 800));
    waiting(&mut state, full, &[1], 600);

    assert!(readmit(&mut state, free, OverflowPolicy::ShrinkNeighbors).is_empty());
    assert_eq!(
        readmit(&mut state, free, OverflowPolicy::MoveToOutput),
        vec![window]
    );
    let snapshot = state.window(window).unwrap();
    assert_eq!((snapshot.output(), snapshot.is_floating()), (free, false));
}

/// The window limit minimizes what goes over it, so a full output has no place to offer.
#[test]
fn a_window_does_not_return_over_the_window_limit() {
    use tessera_core::overflow::{OverflowPolicy, readmit};

    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 2000, 800));
    learn_width(&mut state, 1, output, 100);
    learn_width(&mut state, 2, output, 100);
    waiting(&mut state, output, &[3], 100);
    std::sync::Arc::make_mut(&mut state.policy).window_max_count = 2;
    assert!(readmit(&mut state, output, OverflowPolicy::ShrinkNeighbors).is_empty());

    std::sync::Arc::make_mut(&mut state.policy).window_max_count = 3;
    assert_eq!(
        readmit(&mut state, output, OverflowPolicy::ShrinkNeighbors),
        vec![WindowId::new(3)]
    );
}

#[test]
fn set_window_floating_true_promotes_overflow_float_to_manual_float() {
    use tessera_core::overflow::{OverflowPolicy, readmit};
    use tessera_core::{Command, apply_command};

    let output = OutputId::new(0);
    let window = WindowId::new(1);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1000, 800));
    learn_width(&mut state, 1, output, 900);
    state
        .window_mut(window)
        .unwrap()
        .model
        .set_overflow_float(Some(Default::default()));

    apply_command(
        &mut state,
        Command::SetWindowFloating {
            window,
            floating: true,
        },
    )
    .unwrap();

    let cause = state.window(window).unwrap().float_cause();
    assert_eq!(cause, Some(tessera_core::observed::FloatCause::User));
    assert!(readmit(&mut state, output, OverflowPolicy::ShrinkNeighbors).is_empty());
    assert!(state.window(window).unwrap().is_floating());
}

#[test]
fn float_policy_readmission_requires_natural_slot_without_shrinking_neighbors() {
    use tessera_core::overflow::{OverflowPolicy, readmit};

    let output = OutputId::new(0);
    let window = WindowId::new(1);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1000, 800));
    learn_width(&mut state, 1, output, 638);
    state
        .windows
        .insert(WindowId::new(2), window_on(2, output, WorkspaceId::new(0)));
    state
        .window_mut(window)
        .unwrap()
        .model
        .set_overflow_float(Some(Default::default()));

    assert!(readmit(&mut state, output, OverflowPolicy::Float).is_empty());
    assert!(state.window(window).unwrap().is_floating());
}

#[test]
fn the_window_taken_out_is_the_largest_one_without_a_choice_of_the_user() {
    use tessera_core::overflow::window_to_take_out;

    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1000, 800));
    for (id, width) in [(1, 500), (2, 500), (3, 700), (4, 900)] {
        learn_width(&mut state, id, output, width);
    }
    let mut choose = |id, floating| {
        let window = state.window_mut(WindowId::new(id)).unwrap();
        window.model.set_user_float(floating);
        window_to_take_out(&state, output).map(WindowId::raw)
    };
    assert_eq!(choose(4, true), Some(3), "4 floats already");
    assert_eq!(choose(3, false), Some(1), "3 stays; the lowest id wins");
    assert_eq!(choose(1, false), Some(2));
    assert_eq!(choose(2, false), None);
}

/// Where nothing fits, the user can still float a window although the rest stays too large.
#[test]
fn a_window_can_be_floated_while_the_others_do_not_fit() {
    use tessera_core::commands::{Command, Effect, apply_command};

    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1000, 800));
    for id in 1..=3 {
        learn_width(&mut state, id, output, 700);
    }
    let window = WindowId::new(1);
    let float = |floating| Command::SetWindowFloating { window, floating };
    let effects = apply_command(&mut state, float(true)).unwrap().effects;
    assert_eq!(effects, [Effect::Retile { output }]);
    assert!(state.window(window).unwrap().is_floating());
    assert!(apply_command(&mut state, float(false)).is_err());
    assert!(state.window(window).unwrap().is_floating());
}

/// The dimension that fails decides: 1 is the widest, 2 the tallest, 3 the runner-up in both.
#[test]
fn the_window_taken_out_is_the_largest_in_the_dimension_that_fails() {
    use tessera_core::overflow::window_to_take_out;

    let output = OutputId::new(0);
    let chosen = |area, layout, sizes: [(u32, u32); 3]| {
        let mut state = Session::default();
        state.set_work_area(output, area);
        state.set_output_layout(output, layout);
        for (id, (width, height)) in (1..).zip(sizes) {
            let window = window_on(id, output, WorkspaceId::new(0));
            state.windows.insert(window.id(), window);
            let minimum = LearnedMinimum { width, height };
            state.record_learned_minimum(WindowId::new(id), minimum);
        }
        window_to_take_out(&state, output).map(WindowId::raw)
    };
    let sizes = [(700, 100), (100, 700), (600, 600)];
    let landscape = rect(0, 0, 2000, 750);
    let low = rect(0, 0, 1000, 5000);
    assert_eq!(chosen(landscape, LayoutId::Wide, sizes), Some(2), "rows");
    assert_eq!(chosen(low, LayoutId::Column, sizes), Some(1), "columns");
    let narrow = rect(0, 0, 1000, 800);
    let heights = [(0, 700), (0, 700), (0, 600)];
    assert_eq!(chosen(narrow, LayoutId::Wide, heights), Some(1), "a tie");
    assert_eq!(chosen(narrow, LayoutId::Column, heights), None, "it fits");
    let tiny = rect(0, 0, 2, 1);
    assert_eq!(chosen(tiny, LayoutId::Column, sizes), Some(1), "no axis");
    assert_eq!(chosen(tiny, LayoutId::Column, [(0, 0); 3]), None);
}

#[test]
fn a_readmitted_window_can_schedule_another_retile() {
    use tessera_core::overflow::OverflowDrain;

    let mut state = Session::default();
    let output = OutputId::new(0);
    state.set_work_area(output, rect(0, 0, 1000, 800));
    waiting(&mut state, output, &[1], 200);
    let id = WindowId::new(1);
    let mut drain = OverflowDrain::default();
    assert!(drain.note_stuck(output, true));
    assert!(!drain.note_stuck(output, true));
    assert!(drain.schedule(id));
    drain.note_floated(id);
    assert!(state.window(id).unwrap().waits_for_space());
    drain.sync_readmitted(&state);
    assert!(!drain.schedule(id));
    state.window_mut(id).unwrap().model.set_overflow_float(None);
    assert!(!state.window(id).unwrap().waits_for_space());
    drain.sync_readmitted(&state);
    assert!(drain.schedule(id));
}

#[test]
fn configured_and_learned_widths_have_different_remedies() {
    use tessera_core::overflow::{
        OverflowAction, OverflowPolicy, configured_minimum_exceeds, resolve_for_window,
        window_to_take_out,
    };
    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, rect(0, 0, 1000, 800));
    learn_width(&mut state, 1, output, 200);
    learn_width(&mut state, 2, output, 200);
    assert!(!configured_minimum_exceeds(&state, output));
    assert_eq!(
        resolve_for_window(&state, WindowId::new(1), OverflowPolicy::ShrinkNeighbors),
        OverflowAction::Retile
    );
    state.update_policy(|policy| {
        policy.window_minimum_size = WindowMinimumSize {
            width: 600,
            height: 100,
        }
    });
    assert!(configured_minimum_exceeds(&state, output));
    state.update_policy(|policy| policy.window_minimum_size = WindowMinimumSize::default());
    for (id, height) in [(1, 100), (2, 300)] {
        state.record_learned_minimum(WindowId::new(id), LearnedMinimum { width: 600, height });
    }
    assert!(!configured_minimum_exceeds(&state, output));
    assert_eq!(window_to_take_out(&state, output), Some(WindowId::new(1)));
}
#[test]
fn overflow_float_stays_in_its_output_or_overhangs_only_at_the_far_edge() {
    use tessera_core::overflow::overflow_float_frame;
    let mut state = Session::default();
    let large_output = OutputId::new(0);
    let small_output = OutputId::new(1);
    state.set_work_area(large_output, rect(0, 0, 1920, 1080));
    state.set_work_area(small_output, rect(1000, 40, 500, 400));
    let area = state.output_work_area(small_output).unwrap();
    let frame = Rect::new(1300, 350, 800, 600).unwrap();
    for (floor, expected) in [
        (
            LearnedMinimum {
                width: 0,
                height: 0,
            },
            Rect::new(1000, 40, 500, 400).unwrap(),
        ),
        (
            LearnedMinimum {
                width: 800,
                height: 0,
            },
            Rect::new(1000, 40, 800, 400).unwrap(),
        ),
        (
            LearnedMinimum {
                width: 0,
                height: 600,
            },
            Rect::new(1000, 40, 500, 600).unwrap(),
        ),
        (
            LearnedMinimum {
                width: 800,
                height: 600,
            },
            Rect::new(1000, 40, 800, 600).unwrap(),
        ),
    ] {
        assert_eq!(overflow_float_frame(frame, area, floor), expected);
    }
}

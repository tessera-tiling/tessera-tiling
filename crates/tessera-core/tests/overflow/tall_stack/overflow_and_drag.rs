// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn overflow_preserves_the_larger_window_outside_a_failing_bsp_branch() {
    let mut state = tall(&[1, 2, 3]);
    state.set_work_area(OUTPUT, rect(0, 0, 1800, 1000));
    state.set_output_layout(OUTPUT, LayoutId::Bsp);
    for (id, height) in [(1, 900), (2, 600), (3, 600)] {
        state.set_declared_minimum(WindowId::new(id), LearnedMinimum { width: 0, height });
    }
    assert_eq!(window_to_take_out(&state, OUTPUT), Some(WindowId::new(2)));
}

#[test]
fn overflow_tries_a_containing_bsp_split_when_its_failing_branch_is_protected() {
    let mut state = tall(&[1, 2, 3]);
    state.set_work_area(OUTPUT, rect(0, 0, 1800, 1000));
    state.set_output_layout(OUTPUT, LayoutId::Bsp);
    for id in [2, 3].map(WindowId::new) {
        state.set_declared_minimum(
            id,
            LearnedMinimum {
                width: 0,
                height: 600,
            },
        );
        state.window_mut(id).unwrap().model.set_user_float(false);
    }
    assert_eq!(window_to_take_out(&state, OUTPUT), Some(WindowId::new(1)));
    assert_eq!(state.tiled_window_ids(OUTPUT), [1, 2, 3].map(WindowId::new));
}

#[test]
fn overflow_removes_an_unconstrained_tile_to_free_the_gap() {
    let mut state = tall(&SEPARATE);
    // The two outer margins leave 1005 points for client frames and internal gaps.
    state.set_work_area(OUTPUT, rect(0, 40, 1800, 1015));
    for id in [2, 3].map(WindowId::new) {
        state.set_declared_minimum(
            id,
            LearnedMinimum {
                width: 0,
                height: 500,
            },
        );
        state.window_mut(id).unwrap().model.set_user_float(false);
    }
    assert!(state.placements_for_output(OUTPUT).is_err());
    assert_eq!(window_to_take_out(&state, OUTPUT), Some(WindowId::new(4)));

    state.set_work_area(OUTPUT, rect(0, 40, 1800, 1014));
    assert_eq!(window_to_take_out(&state, OUTPUT), None);
}

#[test]
fn overflow_uses_the_first_failing_axis_of_an_aggregate_grid() {
    let mut state = tall(&SEPARATE);
    state.set_work_area(OUTPUT, rect(0, 0, 1000, 1100));
    state.set_output_layout(OUTPUT, LayoutId::Grid);
    for (id, width, height) in [(1, 600, 0), (2, 600, 600), (4, 0, 600)] {
        state.set_declared_minimum(WindowId::new(id), LearnedMinimum { width, height });
    }
    assert_eq!(window_to_take_out(&state, OUTPUT), Some(WindowId::new(2)));
}

#[test]
fn late_stack_floors_reach_overflow_instead_of_creating_a_third_column() {
    let mut state = tall(&STACKED);
    for id in [3, 1] {
        state.record_learned_minimum(WindowId::new(id), FLOOR);
    }
    let planned = state.placements_for_output(OUTPUT);
    assert!(
        matches!(&planned, Err(CoreError::Layout(error)) if error.is_refusal()),
        "two 600-high windows cannot share a 1119-high stack: {planned:?}"
    );
    assert_eq!(window_to_take_out(&state, OUTPUT), Some(WindowId::new(1)));
    assert_eq!(state.tiled_window_ids(OUTPUT), STACKED.map(WindowId::new));
}

#[test]
fn a_taller_main_pane_cannot_be_evicted_for_a_failing_secondary_stack() {
    let mut state = tall(&STACKED);
    for id in [3, 1] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    state.set_declared_minimum(
        WindowId::new(4),
        LearnedMinimum {
            width: 800,
            height: 1000,
        },
    );
    assert_eq!(window_to_take_out(&state, OUTPUT), Some(WindowId::new(1)));
}

#[test]
fn a_reachable_drag_beside_an_800_wide_stack_keeps_the_new_divider() {
    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let main = WindowId::new(1);
    let before = state.placements_for_output(OUTPUT).unwrap();
    assert_eq!(before[0].frame.width(), 985);
    state.window_mut(main).unwrap().observed.frame = Some(before[0].frame);
    let target = rect(5, 45, 865, 1119);
    let ratio = state.recommend_main_pane_ratio(main, target).unwrap();
    apply_command(&mut state, Command::SetMainPaneRatio(ratio)).unwrap();
    let after = state.placements_for_output(OUTPUT).unwrap();
    assert!(after[0].frame.width().abs_diff(865) <= 2);
    assert!(after[1..].iter().all(|p| p.frame.width() >= 800));
}

#[test]
fn a_drag_past_a_stack_minimum_stores_the_reachable_boundary() {
    let mut state = tall(&SEPARATE);
    let main = WindowId::new(1);
    let stack = WindowId::new(3);
    state.set_declared_minimum(stack, FLOOR);
    apply_command(&mut state, Command::SetMainPaneRatio(865.0 / 1785.0)).unwrap();
    let before = state.placements_for_output(OUTPUT).unwrap()[0].frame;
    state.window_mut(main).unwrap().observed.frame = Some(before);
    let ratio = state
        .recommend_main_pane_ratio(main, rect(5, 45, 995, 1119))
        .unwrap();
    apply_command(&mut state, Command::SetMainPaneRatio(ratio)).unwrap();
    assert_eq!(
        state.placements_for_output(OUTPUT).unwrap()[0]
            .frame
            .width(),
        985
    );
    state.set_declared_minimum(stack, LearnedMinimum::default());
    assert_eq!(
        state.placements_for_output(OUTPUT).unwrap()[0]
            .frame
            .width(),
        985
    );
}

#[test]
fn an_opening_width_probe_does_not_move_the_neighbours_divider() {
    let mut state = tall(&SEPARATE);
    state.set_declared_minimum(WindowId::new(3), FLOOR);
    let before = state.placements_for_output(OUTPUT).unwrap();
    let main = WindowId::new(1);
    state.observe_clamp(
        main,
        SettleOutcome {
            window: main,
            status: SettleStatus::Clamped,
            requested: before[0].frame,
            effective: rect(5, 45, 740, 1119),
        },
    );
    let after = state.placements_for_output(OUTPUT).unwrap();
    assert_eq!(after[1..], before[1..], "one sample is not a width limit");
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        failure_persistence: None,
        rng_seed: RngSeed::Fixed(0x751_0800_0600),
        ..ProptestConfig::default()
    })]
    #[test]
    fn same_final_order_and_limits_give_the_same_arrangement(
        mut order in Just(SEPARATE.to_vec()).prop_shuffle(),
        swaps in prop::collection::vec((0usize..4, 1usize..4), 0..6),
        stacked in any::<bool>(),
        first in prop_oneof![Just(1u64), Just(3u64)],
    ) {
        let target = if stacked { STACKED } else { SEPARATE };
        let mut direct = tall(&target);
        let mut moved = tall(&order);
        moved.record_learned_minimum(WindowId::new(first), FLOOR);
        for (i, offset) in swaps {
            let j = (i + offset) % 4;
            apply_command(&mut moved, swap(order[i], order[j])).unwrap();
            order.swap(i, j);
        }
        for (i, id) in target.iter().enumerate() {
            let j = order.iter().position(|other| other == id).unwrap();
            if i != j {
                apply_command(&mut moved, swap(order[i], order[j])).unwrap();
                order.swap(i, j);
            }
        }
        moved.record_learned_minimum(WindowId::new(4 - first), FLOOR);
        for id in [1, 3] {
            direct.set_declared_minimum(WindowId::new(id), FLOOR);
        }
        prop_assert_eq!(moved.tiled_window_ids(OUTPUT), target.map(WindowId::new));
        prop_assert_eq!(moved.placements_for_output(OUTPUT), direct.placements_for_output(OUTPUT));
        prop_assert_eq!(window_to_take_out(&moved, OUTPUT), window_to_take_out(&direct, OUTPUT));
    }
}

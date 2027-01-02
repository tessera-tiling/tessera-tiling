// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_swap_that_cannot_keep_the_stack_preserves_the_main_pane_and_order() {
    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let before = state.placements_for_output(OUTPUT).unwrap();
    assert_eq!(before[0].frame, rect(5, 45, 985, 1119));
    let result = apply_command(&mut state, swap(1, 4));
    let after = state.placements_for_output(OUTPUT).unwrap();
    assert_eq!(state.effective(Some(OUTPUT)).layout(), LayoutId::Tall);
    assert_eq!(after, before, "the impossible swap must not change Tall");
    assert!(matches!(result, Err(CoreError::ExchangeRefused(_))));
}
#[test]
fn swap_offer_rank_finds_wide_without_changing_the_current_arrangement() {
    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let before = state.placements_for_output(OUTPUT).unwrap();
    let CoreError::ExchangeRefused(facts) = apply_command(&mut state, swap(1, 4)).unwrap_err()
    else {
        panic!("expected an exchange refusal");
    };
    let unchanged = state.clone();
    assert_eq!(
        tessera_core::layout::suggest_builtin_swap_layout(&state, &facts).map(|(layout, _)| layout),
        Some(LayoutId::Wide)
    );
    assert_eq!(state.placements_for_output(OUTPUT).unwrap(), before);
    assert_eq!(state.effective(Some(OUTPUT)).layout(), LayoutId::Tall);
    assert_eq!(state, unchanged);
}

#[test]
fn xfce_scaled_swap_fixture_suggests_wide_without_mutation() {
    let mut state = tall(&SEPARATE);
    state.set_work_area(OUTPUT, rect(0, 0, 2048, 1127));
    for id in [1, 3] {
        state.set_declared_minimum(
            WindowId::new(id),
            LearnedMinimum {
                width: 910,
                height: 598,
            },
        );
    }
    let before = state.placements_for_output(OUTPUT).unwrap();
    let CoreError::ExchangeRefused(facts) = apply_command(&mut state, swap(1, 4)).unwrap_err()
    else {
        panic!("expected an exchange refusal");
    };
    assert_eq!(
        tessera_core::layout::suggest_builtin_swap_layout(&state, &facts).map(|(layout, _)| layout),
        Some(LayoutId::Wide)
    );
    assert_eq!(state.placements_for_output(OUTPUT).unwrap(), before);
}

#[test]
fn xfce_default_tall_ratio_swap_suggests_wide() {
    let mut state = tall(&SEPARATE);
    state.set_work_area(OUTPUT, rect(0, 0, 2048, 1152));
    apply_command(&mut state, Command::SetMainPaneRatio(0.5)).unwrap();
    let unconstrained = state.placements_for_output(OUTPUT).unwrap();
    for id in [1, 3] {
        state.set_declared_minimum(
            WindowId::new(id),
            LearnedMinimum {
                width: 910,
                height: 612,
            },
        );
    }
    let before = state.placements_for_output(OUTPUT).unwrap();
    eprintln!("unconstrained={unconstrained:?}; constrained={before:?}");
    let CoreError::ExchangeRefused(facts) = apply_command(&mut state, swap(1, 4)).unwrap_err()
    else {
        panic!("expected an exchange refusal");
    };
    assert_eq!(
        tessera_core::layout::suggest_builtin_swap_layout(&state, &facts).map(|(layout, _)| layout),
        Some(LayoutId::Wide)
    );
    assert_eq!(state.placements_for_output(OUTPUT).unwrap(), before);
}

#[test]
fn kde_asymmetric_frame_minima_suggest_a_layout_that_holds_the_exchange() {
    let mut state = tall(&SEPARATE);
    state.set_work_area(OUTPUT, rect(0, 0, 1600, 900));
    apply_command(&mut state, Command::SetMainPaneRatio(0.5)).unwrap();
    for (id, height) in [(1, 678), (3, 278)] {
        state.set_declared_minimum(WindowId::new(id), LearnedMinimum { width: 711, height });
    }
    let before = state.placements_for_output(OUTPUT).unwrap();
    let CoreError::ExchangeRefused(facts) = apply_command(&mut state, swap(1, 4)).unwrap_err()
    else {
        panic!("expected an exchange refusal")
    };
    let suggested =
        tessera_core::layout::suggest_builtin_swap_layout(&state, &facts).map(|(layout, _)| layout);
    assert_eq!(suggested, Some(LayoutId::ThreeColumnLeft));
    assert_eq!(state.placements_for_output(OUTPUT).unwrap(), before);
    // Binary split would put both 711 wide windows side by side once they have changed places,
    // although its stored tree, with the windows not exchanged, still has room.
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &facts, Vec::new()).unwrap();
    let bsp = plan
        .candidate(&tessera_core::layout::SwapChoice::Builtin(LayoutId::Bsp))
        .unwrap();
    assert!(matches!(
        bsp.placements_for_output(OUTPUT),
        Err(CoreError::Layout(
            tessera_core::layout::LayoutError::GroupFloorsExceedArea(_)
        ))
    ));
}

#[test]
fn swap_offer_copy_group_floor_identifies_only_maximum_contributors() {
    for (second_width, expected) in [(300, vec![3, 4]), (950, vec![3, 2, 4])] {
        let mut state = tall(&SEPARATE);
        for (id, width) in [(1, 100), (2, second_width), (3, 950), (4, 950)] {
            state.set_declared_minimum(WindowId::new(id), LearnedMinimum { width, height: 0 });
        }
        let CoreError::ExchangeRefused(refusal) =
            apply_command(&mut state, swap(1, 3)).unwrap_err()
        else {
            panic!("expected exchange refusal");
        };
        let tessera_core::layout::LayoutError::GroupFloorsExceedArea(group) = &refusal.reason
        else {
            panic!("expected a grouped floor refusal");
        };
        let expected = expected.into_iter().map(WindowId::new).collect::<Vec<_>>();
        assert_eq!(group.contributors, expected);
        let (_, ids) = refusal.conflicting_members().expect("group contributors");
        assert_eq!(ids, expected);
    }
}
#[test]
fn swap_offer_rank_rejects_a_stale_destination() {
    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let CoreError::ExchangeRefused(mut facts) = apply_command(&mut state, swap(1, 4)).unwrap_err()
    else {
        panic!("expected an exchange refusal");
    };
    facts.destinations[0].rank = Some(999);
    assert_eq!(
        tessera_core::layout::suggest_builtin_swap_layout(&state, &facts).map(|(layout, _)| layout),
        None
    );
}

#[test]
fn swap_offer_rank_does_not_propose_a_partial_cross_output_exchange() {
    let mut state = tall(&SEPARATE);
    let other = OutputId::new(1);
    state.set_work_area(other, rect(1800, 40, 700, 1129));
    apply_command(&mut state, Command::AddWindow(Box::new(window(5)))).unwrap();
    state
        .move_window_to_output(
            WindowId::new(5),
            other,
            tessera_core::observed::MoveOrigin::User,
        )
        .unwrap();
    state.set_declared_minimum(WindowId::new(1), FLOOR);
    let CoreError::ExchangeRefused(facts) = apply_command(&mut state, swap(1, 5)).unwrap_err()
    else {
        panic!("expected an exchange refusal");
    };
    let unchanged = state.clone();
    assert_eq!(
        tessera_core::layout::suggest_builtin_swap_layout(&state, &facts).map(|(layout, _)| layout),
        None
    );
    assert_eq!(state, unchanged);
}

#[test]
fn swap_offer_trial_stages_the_requested_order_without_committing_it() {
    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let before = state.clone();
    let trial =
        tessera_core::commands::stage_swap(&state, WindowId::new(1), WindowId::new(4)).unwrap();
    assert_eq!(trial.tiled_window_ids(OUTPUT), STACKED.map(WindowId::new));
    assert_eq!(state, before);
}

#[test]
fn swap_offer_trial_stages_both_outputs_without_moving_the_session() {
    let mut state = tall(&SEPARATE);
    let other = OutputId::new(1);
    state.set_work_area(other, rect(1800, 40, 700, 1129));
    apply_command(&mut state, Command::AddWindow(Box::new(window(5)))).unwrap();
    state
        .move_window_to_output(
            WindowId::new(5),
            other,
            tessera_core::observed::MoveOrigin::User,
        )
        .unwrap();
    state.set_declared_minimum(WindowId::new(1), FLOOR);
    let before = state.clone();
    let trial =
        tessera_core::commands::stage_swap(&state, WindowId::new(1), WindowId::new(5)).unwrap();
    assert_eq!(
        trial.tiled_window_ids(OUTPUT),
        [5, 2, 3, 4].map(WindowId::new)
    );
    assert_eq!(trial.tiled_window_ids(other), [WindowId::new(1)]);
    assert_eq!(state, before);
}

#[test]
fn swap_offer_rank_accepts_a_thin_main_when_the_plan_fits() {
    use tessera_core::layout::{
        Placement, SwapCandidateOutput, SwapChoice, SwapRanking, SwapSearchResult,
        score_swap_candidate,
    };
    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let before = state.placements_for_output(OUTPUT).unwrap();
    let trial =
        tessera_core::commands::stage_swap(&state, WindowId::new(1), WindowId::new(4)).unwrap();
    let frames = [
        (4, 5, 45, 100, 1119),
        (1, 105, 45, 800, 600),
        (2, 105, 645, 800, 519),
        (3, 905, 45, 890, 1119),
    ]
    .map(|(id, x, y, width, height)| Placement {
        window: WindowId::new(id),
        frame: rect(x, y, width, height),
    });
    let score = score_swap_candidate(
        &trial,
        &[SwapCandidateOutput {
            output: OUTPUT,
            before: &before,
            after: &frames,
            main: Some(WindowId::new(4)),
        }],
        WindowId::new(1),
        WindowId::new(4),
    )
    .expect("a narrow main does not invalidate a fitting plan");
    let thin = SwapChoice::Custom("thin".into());
    let other = SwapChoice::Builtin(LayoutId::Wide);
    let mut ranking = SwapRanking::new([(other.clone(), 0), (thin.clone(), usize::MAX)]);
    ranking.answer(&other, Ok(None));
    ranking.answer(&thin, Ok(Some(score)));
    assert_eq!(ranking.result(), SwapSearchResult::Found(thin));
}
#[test]
fn swap_offer_rank_accepts_valid_script_geometry_and_rejects_shared_slots() {
    use tessera_core::layout::{SwapCandidateOutput, score_swap_candidate};

    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let before = state.placements_for_output(OUTPUT).unwrap();
    let mut trial =
        tessera_core::commands::stage_swap(&state, WindowId::new(1), WindowId::new(4)).unwrap();
    trial.set_output_layout(OUTPUT, LayoutId::Wide);
    let mut frames = trial.placements_for_output(OUTPUT).unwrap();
    let score = |frames: &[tessera_core::layout::Placement]| {
        score_swap_candidate(
            &trial,
            &[SwapCandidateOutput {
                output: OUTPUT,
                before: &before,
                after: frames,
                main: Some(WindowId::new(4)),
            }],
            WindowId::new(1),
            WindowId::new(4),
        )
    };
    assert!(score(&frames).is_some());
    let mut restricted = trial.clone();
    restricted.update_policy(|policy| policy.window_minimum_size.width = 1000);
    assert!(
        score_swap_candidate(
            &restricted,
            &[SwapCandidateOutput {
                output: OUTPUT,
                before: &before,
                after: &frames,
                main: Some(WindowId::new(4))
            }],
            WindowId::new(1),
            WindowId::new(4),
        )
        .is_none()
    );
    let mut padded = trial.clone();
    padded.update_policy(|policy| policy.screen_padding.insets.left = 200);
    assert!(
        score_swap_candidate(
            &padded,
            &[SwapCandidateOutput {
                output: OUTPUT,
                before: &before,
                after: &frames,
                main: Some(WindowId::new(4))
            }],
            WindowId::new(1),
            WindowId::new(4),
        )
        .is_none()
    );
    frames[1].frame = frames[0].frame;
    assert!(score(&frames).is_none());
}

#[test]
fn swap_offer_rank_waits_for_all_trials_and_breaks_ties_by_cycle_order() {
    use tessera_core::layout::{
        SwapChoice, SwapRanking, SwapSearchResult, suggest_builtin_swap_layout,
    };
    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let CoreError::ExchangeRefused(facts) = apply_command(&mut state, swap(1, 4)).unwrap_err()
    else {
        panic!("expected refusal")
    };
    let (_, score) = suggest_builtin_swap_layout(&state, &facts).unwrap();
    let builtin = SwapChoice::Builtin(LayoutId::Wide);
    let custom = SwapChoice::Custom("spiral".into());
    let mut search = SwapRanking::new([(builtin.clone(), 0), (custom.clone(), 1)]);
    search.answer(&custom, Ok(Some(score.clone())));
    assert_eq!(search.result(), SwapSearchResult::Waiting);
    search.answer(&builtin, Ok(Some(score)));
    assert_eq!(search.result(), SwapSearchResult::Found(builtin));

    let mut failed = SwapRanking::new([(custom.clone(), 0)]);
    failed.answer(&custom, Err(()));
    let mut complete = SwapRanking::new([(custom.clone(), 0)]);
    complete.answer(&custom, Ok(None));
    complete.answer(&custom, Err(()));
    assert_eq!(complete.result(), SwapSearchResult::NoFit);
    assert_eq!(failed.result(), SwapSearchResult::Incomplete);
}

#[test]
fn swap_offer_stays_current_when_a_window_without_a_tile_appears() {
    let mut state = tall(&SEPARATE);
    let plan = refused_plan(&mut state);
    let mut own = window(5);
    own.observed.own_process = tessera_core::observed::Observed::Known(true);
    apply_command(&mut state, Command::AddWindow(Box::new(own))).unwrap();
    assert!(plan.witness.is_current(&state));
}

#[test]
fn swap_offer_bsp_candidate_carries_the_exchange_into_the_stored_tree() {
    use tessera_core::layout::SwapChoice;
    let mut state = tall(&SEPARATE);
    let plan = refused_plan(&mut state);
    let tree = |session: &Session| {
        let area = &session.areas[&session.area_key(session.workspace, OUTPUT)];
        area.bsp.as_ref().unwrap().windows().to_vec()
    };
    let candidate = plan.candidate(&SwapChoice::Builtin(LayoutId::Bsp)).unwrap();
    assert_eq!(tree(&candidate), STACKED.map(WindowId::new));
    assert_eq!(tree(&state), SEPARATE.map(WindowId::new));
}

#[test]
fn swap_offer_bsp_candidate_exchanges_a_window_that_the_stored_tree_lacks() {
    use tessera_core::layout::SwapChoice;
    let mut state = tall(&SEPARATE);
    // Window 4 was observed after another layout replaced Binary split.
    let key = state.area_key(state.workspace, OUTPUT);
    let mut stored = tessera_core::layout::bsp::BspTree::new();
    for id in [1, 2, 3] {
        stored.insert(WindowId::new(id));
    }
    state.areas.get_mut(&key).unwrap().bsp = Some(stored);
    let plan = refused_plan(&mut state);
    let candidate = plan.candidate(&SwapChoice::Builtin(LayoutId::Bsp)).unwrap();
    let tree = candidate.areas[&key].bsp.as_ref().unwrap();
    assert_eq!(tree.windows(), STACKED.map(WindowId::new));
}

#[test]
fn a_refused_exchange_reports_its_proposed_stack() {
    let mut state = tall(&SEPARATE);
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let CoreError::ExchangeRefused(facts) = apply_command(&mut state, swap(1, 4)).unwrap_err()
    else {
        panic!("expected an exchange refusal");
    };
    assert_eq!(facts.output, OUTPUT);
    assert_eq!(facts.layout, LayoutId::Tall);
    assert_eq!(
        facts.reason,
        tessera_core::layout::LayoutError::StripFloorsExceedArea {
            axis: tessera_core::layout::SizeAxis::Height,
            first: 1,
            end: 4,
            required: 1210,
            available: 1119,
        }
    );
    assert_eq!(facts.gaps, Some(10));
    assert_eq!(
        facts.members,
        [
            (WindowId::new(2), 0, 0),
            (WindowId::new(3), 800, 600),
            (WindowId::new(1), 800, 600)
        ]
    );
    assert_eq!(
        facts
            .destinations
            .iter()
            .map(|d| (d.window, d.output, d.rank))
            .collect::<Vec<_>>(),
        [
            (WindowId::new(1), OUTPUT, Some(4)),
            (WindowId::new(4), OUTPUT, Some(1))
        ]
    );
    let text = facts.to_string();
    assert!(
        text.contains("window 1 from output 0 rank 1 to output 0 rank 4"),
        "{text}"
    );
    assert!(text.contains("declared 800x600"), "{text}");
}

#[test]
fn exchange_refuses_if_only_one_destination_fits() {
    let mut state = tall(&SEPARATE);
    let other = OutputId::new(1);
    state.set_work_area(other, rect(1800, 40, 700, 1129));
    apply_command(&mut state, Command::AddWindow(Box::new(window(5)))).unwrap();
    state
        .move_window_to_output(
            WindowId::new(5),
            other,
            tessera_core::observed::MoveOrigin::User,
        )
        .unwrap();
    state.set_declared_minimum(WindowId::new(1), FLOOR);
    let before = [OUTPUT, other].map(|output| state.placements_for_output(output).unwrap());
    assert!(
        matches!(apply_command(&mut state, swap(1, 5)), Err(CoreError::ExchangeRefused(facts)) if facts.output == other)
    );
    assert_eq!(
        [OUTPUT, other].map(|output| state.placements_for_output(output).unwrap()),
        before
    );
}

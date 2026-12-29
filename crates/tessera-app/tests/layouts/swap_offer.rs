// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::{Arc, Mutex};

use tessera_app::{EvaluationOutcome, LayoutResult, swap_search::SwapSearch};
use tessera_app_test_support::FakeCustomLayouts;
use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{
    LayoutId, Placement, SwapChoice, SwapSearchResult, WindowFrameMargins, WindowId,
};
use tessera_core::overflow::LearnedMinimum;
use tessera_core::{CoreError, OutputId, Session, Window, WorkspaceId};
use tessera_i18n::Localizer;

fn refused_swap() -> (Session, Box<tessera_core::error::ExchangeRefusal>) {
    let output = OutputId::new(0);
    let mut state = Session::default();
    state.set_work_area(output, Rect::new(0, 40, 1800, 1129).unwrap());
    state.set_output_layout(output, LayoutId::Tall);
    state.update_policy(|policy| {
        policy.new_windows_to_main = false;
        policy.custom_layouts = true;
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 5,
        };
    });
    for id in 1..=4 {
        apply_command(
            &mut state,
            Command::AddWindow(Box::new(Window::new(
                WindowId::new(id),
                output,
                WorkspaceId::new(0),
            ))),
        )
        .unwrap();
    }
    apply_command(&mut state, Command::SetMainPaneRatio(0.751)).unwrap();
    for id in [1, 3] {
        state.set_declared_minimum(
            WindowId::new(id),
            LearnedMinimum {
                width: 800,
                height: 600,
            },
        );
    }
    let CoreError::ExchangeRefused(refusal) = apply_command(
        &mut state,
        Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(4),
        },
    )
    .unwrap_err() else {
        panic!("expected refusal")
    };
    (state, refusal)
}
#[test]
fn swap_offer_copy_names_the_conflicting_windows_not_the_requested_pair() {
    let (_, refusal) = refused_swap();
    let localizer = Localizer::with_locale("en");
    let text = tessera_ui::hud::swap_conflict_text(&refusal, &localizer, |id| match id.raw() {
        1 => Some("Messages".into()),
        2 => Some("Firefox".into()),
        3 => Some("Music".into()),
        4 => Some("Terminal".into()),
        _ => None,
    });
    assert_eq!(text, "Music and Messages do not fit in the same column.");
}
#[test]
fn swap_offer_copy_handles_a_shared_or_anonymous_application() {
    let (_, refusal) = refused_swap();
    let localizer = Localizer::with_locale("en");
    let same = tessera_ui::hud::swap_conflict_text(&refusal, &localizer, |_| Some("Music".into()));
    assert_eq!(same, "The Music windows do not fit in the same column.");
    let anonymous = tessera_ui::hud::swap_conflict_text(&refusal, &localizer, |_| None);
    assert_eq!(anonymous, "These windows do not fit together here.");
    let mut single = *refusal;
    single
        .members
        .retain(|(window, _, _)| *window == WindowId::new(3));
    let text = tessera_ui::hud::swap_conflict_text(&single, &localizer, |_| None);
    assert_eq!(text, "An application does not fit in its assigned space.");
}

#[test]
fn swap_offer_copy_group_names_only_maximum_contributors() {
    let (mut state, _) = refused_swap();
    for (id, width) in [(1, 100), (2, 300), (3, 950), (4, 950)] {
        state.set_declared_minimum(WindowId::new(id), LearnedMinimum { width, height: 0 });
    }
    let CoreError::ExchangeRefused(refusal) = apply_command(
        &mut state,
        Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(3),
        },
    )
    .unwrap_err() else {
        panic!("expected refusal")
    };
    let text =
        tessera_ui::hud::swap_conflict_text(&refusal, &Localizer::with_locale("en"), |id| match id
            .raw()
        {
            1 => Some("Messages".into()),
            2 => Some("Firefox".into()),
            3 => Some("Music".into()),
            4 => Some("Terminal".into()),
            _ => None,
        });
    assert_eq!(text, "Music and Terminal do not fit in the same row.");
}
#[test]
fn swap_offer_trial_can_select_a_better_custom_layout_without_mutation() {
    let (state, refusal) = refused_swap();
    let original = state.clone();
    let output = OutputId::new(0);
    let answers = Arc::new(Mutex::new(Vec::new()));
    let mut port =
        FakeCustomLayouts::with_scripts(&[("balanced", "source")]).trial_answered_by(&answers);
    let localizer = Localizer::with_locale("en-US");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 11, true).unwrap();
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Waiting
    );
    let frames = [
        (4, 0, 40, 1000, 520),
        (2, 1000, 40, 800, 520),
        (3, 0, 560, 900, 609),
        (1, 900, 560, 900, 609),
    ]
    .into_iter()
    .map(|(id, x, y, w, h)| Placement {
        window: WindowId::new(id),
        frame: Rect::new(x, y, w, h).unwrap(),
    })
    .collect();
    answers.lock().unwrap().push((
        output,
        LayoutResult::Done(EvaluationOutcome {
            placements: frames,
            main_window: Some(WindowId::new(4)),
            state: None,
        }),
    ));
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Found(SwapChoice::Custom("balanced".into()))
    );
    assert_eq!(state, original);
    assert_eq!(
        search.original_frames()[&output],
        state.placements_for_output(output).unwrap()
    );
    let offered_frames = search.selected_frames().unwrap()[&output].clone();
    let choice = SwapChoice::Custom("balanced".into());
    let mut preflight =
        SwapSearch::begin_for_choice(&mut port, &state, &refusal, &localizer, 20, true, &choice)
            .unwrap();
    assert_eq!(
        preflight.poll(&mut port, &state, &localizer),
        SwapSearchResult::Waiting
    );
    answers.lock().unwrap().push((
        output,
        LayoutResult::Done(EvaluationOutcome {
            placements: offered_frames.clone(),
            main_window: Some(WindowId::new(4)),
            state: None,
        }),
    ));
    assert_eq!(
        preflight.poll(&mut port, &state, &localizer),
        SwapSearchResult::Found(choice)
    );
    assert_eq!(
        preflight.selected_frames().unwrap()[&output],
        offered_frames
    );
    use tessera_app::CustomLayoutPort;
    port.activate(tessera_app::ActiveCustomLayout::new("balanced", "changed"));
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Incomplete
    );
}

#[test]
fn swap_search_refuses_a_stale_authorization_projection() {
    use tessera_app::CustomLayoutPort;
    let (state, refusal) = refused_swap();
    let mut port = FakeCustomLayouts::with_scripts(&[("balanced", "source")]);
    assert!(
        SwapSearch::begin(
            &mut port,
            &state,
            &refusal,
            &Localizer::with_locale("en"),
            20,
            false
        )
        .is_err()
    );
    assert_eq!(port.pending_jobs(), 0);
}

#[test]
fn swap_offer_never_searches_or_accepts_a_custom_layout_without_access() {
    let (mut state, refusal) = refused_swap();
    state.update_policy(|policy| policy.custom_layouts = false);
    let mut port = FakeCustomLayouts::with_scripts(&[("balanced", "source")]);
    let localizer = Localizer::with_locale("en");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 21, false).unwrap();
    assert!(matches!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Found(SwapChoice::Builtin(_)) | SwapSearchResult::NoFit
    ));
    assert!(
        SwapSearch::begin_for_choice(
            &mut port,
            &state,
            &refusal,
            &localizer,
            22,
            false,
            &SwapChoice::Custom("balanced".into()),
        )
        .is_err()
    );
}

#[test]
fn swap_offer_preflight_rechecks_only_the_chosen_layout_without_mutation() {
    let (state, refusal) = refused_swap();
    let original = state.clone();
    let choice = SwapChoice::Builtin(LayoutId::Wide);
    let mut port = FakeCustomLayouts::with_scripts(&[("unanswered", "source")]);
    let localizer = Localizer::with_locale("en");
    let mut search =
        SwapSearch::begin_for_choice(&mut port, &state, &refusal, &localizer, 19, true, &choice)
            .unwrap();
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Found(choice)
    );
    let frames = search
        .selected_frames()
        .unwrap()
        .get(&OutputId::new(0))
        .unwrap();
    assert_eq!(
        frames.iter().map(|frame| frame.window).collect::<Vec<_>>(),
        [4, 2, 3, 1].map(WindowId::new)
    );
    assert_eq!(state, original);
}
#[test]
fn swap_offer_lifecycle_ignores_an_unrelated_output_change() {
    let (mut state, refusal) = refused_swap();
    state.update_policy(|policy| {
        policy.arrangement = tessera_core::ArrangementMode::IndependentPerOutput
    });
    let other = OutputId::new(1);
    state.set_work_area(other, Rect::new(1800, 40, 1000, 1129).unwrap());
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &refusal, Vec::new()).unwrap();
    state.set_output_layout(other, LayoutId::Column);
    assert!(plan.witness.is_current(&state));
    state.set_output_layout(OutputId::new(0), LayoutId::Column);
    assert!(!plan.witness.is_current(&state));
}
#[test]
fn swap_offer_confirmation_allows_frames_but_not_changed_limits() {
    let (state, refusal) = refused_swap();
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &refusal, Vec::new()).unwrap();
    let mut accepted = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let witness = plan.witness.rebase(&accepted);
    accepted
        .window_mut(WindowId::new(4))
        .unwrap()
        .observed
        .frame = Some(Rect::new(0, 40, 1000, 500).unwrap());
    assert!(!witness.is_current(&accepted));
    assert!(witness.is_current_after_motion(&accepted));
    accepted.set_declared_minimum(
        WindowId::new(4),
        LearnedMinimum {
            width: 1200,
            height: 600,
        },
    );
    assert!(!witness.is_current_after_motion(&accepted));
}
#[test]
fn swap_offer_rollback_restores_survivor_rank_when_partner_disappears() {
    let (state, refusal) = refused_swap();
    let output = OutputId::new(0);
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &refusal, Vec::new()).unwrap();
    let accepted = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let after = plan.witness.rebase(&accepted);
    let mut changed = accepted;
    apply_command(&mut changed, Command::RemoveWindow(WindowId::new(4))).unwrap();
    assert_eq!(
        changed.tiled_window_ids(output),
        [2, 3, 1].map(WindowId::new)
    );
    let (restored, _) =
        plan.witness
            .rollback_unconfirmed(&after, &changed, [WindowId::new(1), WindowId::new(4)]);
    assert_eq!(
        restored.tiled_window_ids(output),
        [1, 2, 3].map(WindowId::new)
    );
    assert!(restored.window(WindowId::new(4)).is_none());
}
#[test]
fn swap_offer_rollback_restores_layout_without_resurrecting_removed_output() {
    let (state, refusal) = refused_swap();
    let output = OutputId::new(0);
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &refusal, Vec::new()).unwrap();
    let accepted = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let after = plan.witness.rebase(&accepted);
    let mut changed = accepted;
    changed.outputs.retain(|candidate| candidate.id != output);
    let (restored, _) =
        plan.witness
            .rollback_unconfirmed(&after, &changed, [WindowId::new(1), WindowId::new(4)]);
    assert!(restored.output(output).is_none());
    assert_eq!(restored.effective(Some(output)).layout(), LayoutId::Tall);
}
#[test]
fn swap_offer_rollback_preserves_a_new_tiled_window() {
    let (state, refusal) = refused_swap();
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &refusal, Vec::new()).unwrap();
    let accepted = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let after = plan.witness.rebase(&accepted);
    let mut changed = accepted;
    apply_command(
        &mut changed,
        Command::AddWindow(Box::new(Window::new(
            WindowId::new(5),
            OutputId::new(0),
            WorkspaceId::new(0),
        ))),
    )
    .unwrap();
    let (restored, _) =
        plan.witness
            .rollback_unconfirmed(&after, &changed, [WindowId::new(1), WindowId::new(4)]);
    assert_eq!(
        restored.tiled_window_ids(OutputId::new(0)),
        [1, 2, 3, 4, 5].map(WindowId::new)
    );
    assert_eq!(
        restored.effective(Some(OutputId::new(0))).layout(),
        LayoutId::Tall
    );
}
#[test]
fn swap_offer_undo_restores_previous_main_selection() {
    let (mut state, refusal) = refused_swap();
    let output = OutputId::new(0);
    let key = state.area_key(state.workspace, output);
    state.areas.entry(key).or_default().previous_main = Some(WindowId::new(2));
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &refusal, Vec::new()).unwrap();
    let accepted = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let inverse = plan
        .witness
        .inverse(&accepted, [WindowId::new(1), WindowId::new(4)]);
    let restored = inverse.restore(&accepted).unwrap();
    assert_eq!(
        restored.areas.get(&key).unwrap().previous_main,
        Some(WindowId::new(2))
    );
}
#[test]
fn swap_offer_undo_restores_only_the_affected_arrangement() {
    let (mut state, refusal) = refused_swap();
    state.update_policy(|policy| {
        policy.arrangement = tessera_core::ArrangementMode::IndependentPerOutput
    });
    let other = OutputId::new(1);
    state.set_work_area(other, Rect::new(1800, 40, 1000, 1129).unwrap());
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &refusal, Vec::new()).unwrap();
    let mut accepted = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let inverse = plan
        .witness
        .inverse(&accepted, [WindowId::new(1), WindowId::new(4)]);
    accepted.set_output_layout(other, LayoutId::Column);
    let restored = inverse.restore(&accepted).unwrap();
    assert_eq!(
        restored.tiled_window_ids(OutputId::new(0)),
        [1, 2, 3, 4].map(WindowId::new)
    );
    assert_eq!(
        restored.effective(Some(OutputId::new(0))).layout(),
        LayoutId::Tall
    );
    assert_eq!(restored.effective(Some(other)).layout(), LayoutId::Column);
    assert!(inverse.restore(&restored).is_err());
}
#[test]
fn swap_offer_trial_stays_invalid_after_the_output_changes_back() {
    let (state, refusal) = refused_swap();
    let mut port = FakeCustomLayouts::with_scripts(&[("balanced", "source")]);
    let localizer = Localizer::with_locale("en-US");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 12, true).unwrap();
    let mut changed = state.clone();
    changed.set_work_area(OutputId::new(0), Rect::new(0, 40, 1600, 1129).unwrap());
    assert_eq!(
        search.poll(&mut port, &changed, &localizer),
        SwapSearchResult::Incomplete
    );
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Incomplete
    );
}

#[test]
fn swap_offer_trial_failure_does_not_erase_a_valid_builtin() {
    let (state, refusal) = refused_swap();
    let answers = Arc::new(Mutex::new(Vec::new()));
    let mut port =
        FakeCustomLayouts::with_scripts(&[("broken", "source")]).trial_answered_by(&answers);
    let localizer = Localizer::with_locale("en-US");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 13, true).unwrap();
    answers.lock().unwrap().push((
        OutputId::new(0),
        LayoutResult::Failed {
            feedback: "timeout".into(),
        },
    ));
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Found(SwapChoice::Builtin(LayoutId::Wide))
    );
}
#[test]
fn swap_offer_trial_rejects_stale_destination_rank() {
    let (state, mut refusal) = refused_swap();
    refusal.destinations[0].rank = Some(999);
    let mut port = FakeCustomLayouts::default();
    let localizer = Localizer::with_locale("en-US");
    assert!(SwapSearch::begin(&mut port, &state, &refusal, &localizer, 15, false).is_err());
}
#[test]
fn suspended_custom_layout_on_another_output_is_never_evaluated() {
    use tessera_app::CustomLayoutPort;
    use tessera_core::model::{ArrangementMode, LayoutChoice};
    let (mut state, _) = refused_swap();
    let other = OutputId::new(1);
    state.update_policy(|policy| {
        policy.arrangement = ArrangementMode::IndependentPerOutput;
        policy.custom_layouts = false;
    });
    state.set_work_area(other, Rect::new(1800, 40, 1000, 1129).unwrap());
    let mut window = Window::new(WindowId::new(5), other, WorkspaceId::new(0));
    window.observed.frame = Some(Rect::new(1805, 45, 990, 1119).unwrap());
    apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
    state.set_declared_minimum(
        WindowId::new(5),
        LearnedMinimum {
            width: 0,
            height: 600,
        },
    );
    state.set_layout_choice(Some(other), LayoutChoice::Custom("other".into()));
    let CoreError::ExchangeRefused(refusal) = apply_command(
        &mut state,
        Command::SwapWindows {
            left: WindowId::new(4),
            right: WindowId::new(5),
        },
    )
    .unwrap_err() else {
        panic!("expected refusal")
    };
    let plan =
        tessera_core::layout::SwapSearchPlan::new(&state, &refusal, vec!["other".into()]).unwrap();
    assert!(
        !plan
            .choices
            .iter()
            .any(|(choice, _)| matches!(choice, SwapChoice::Custom(_)))
    );
    let mut port = FakeCustomLayouts::with_scripts(&[("other", "source")]);
    let localizer = Localizer::with_locale("en");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 14, false).unwrap();
    let result = search.poll(&mut port, &state, &localizer);
    assert!(
        matches!(result, SwapSearchResult::Found(SwapChoice::Builtin(_))),
        "{result:?}"
    );
    assert_eq!(port.pending_jobs(), 0, "a suspended script must not run");
    assert_eq!(state.custom_layout_key(Some(other)), Some("other"));
    let SwapSearchResult::Found(choice) = result else {
        unreachable!()
    };
    let mut preflight =
        SwapSearch::begin_for_choice(&mut port, &state, &refusal, &localizer, 15, false, &choice)
            .unwrap();
    assert_eq!(
        preflight.poll(&mut port, &state, &localizer),
        SwapSearchResult::Found(choice.clone())
    );
    assert_eq!(port.pending_jobs(), 0);
    let accepted = plan.candidate(&choice).unwrap();
    assert_eq!(
        preflight.selected_frames().unwrap()[&other],
        accepted.placements_for_output(other).unwrap()
    );
    let inverse = plan
        .witness
        .inverse(&accepted, [WindowId::new(4), WindowId::new(5)]);
    let restored = inverse.restore(&accepted).unwrap();
    assert_eq!(restored.custom_layout_key(Some(other)), Some("other"));
    assert_eq!(port.pending_jobs(), 0);
}

#[test]
fn swap_offer_trial_checks_an_unchanged_custom_layout_on_the_other_output() {
    use tessera_core::model::{ArrangementMode, LayoutChoice};
    let (mut state, _) = refused_swap();
    let other = OutputId::new(1);
    state.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
    state.set_work_area(other, Rect::new(1800, 40, 1000, 1129).unwrap());
    let mut window = Window::new(WindowId::new(5), other, WorkspaceId::new(0));
    window.observed.frame = Some(Rect::new(1805, 45, 990, 1119).unwrap());
    apply_command(&mut state, Command::AddWindow(Box::new(window))).unwrap();
    state.set_declared_minimum(
        WindowId::new(5),
        LearnedMinimum {
            width: 0,
            height: 600,
        },
    );
    state.set_layout_choice(Some(other), LayoutChoice::Custom("other".into()));
    let CoreError::ExchangeRefused(refusal) = apply_command(
        &mut state,
        Command::SwapWindows {
            left: WindowId::new(4),
            right: WindowId::new(5),
        },
    )
    .unwrap_err() else {
        panic!("expected refusal")
    };
    let original = state.clone();
    let answers = Arc::new(Mutex::new(Vec::new()));
    let mut port =
        FakeCustomLayouts::with_scripts(&[("other", "source")]).trial_answered_by(&answers);
    let localizer = Localizer::with_locale("en-US");
    let mut search = SwapSearch::begin(&mut port, &state, &refusal, &localizer, 14, true).unwrap();
    answers.lock().unwrap().push((
        OutputId::new(0),
        LayoutResult::Failed {
            feedback: "not selected".into(),
        },
    ));
    assert_eq!(
        search.poll(&mut port, &state, &localizer),
        SwapSearchResult::Waiting
    );
    let mut result = SwapSearchResult::Waiting;
    for _ in 0..=LayoutId::ALL.len() {
        answers.lock().unwrap().push((
            other,
            LayoutResult::Done(EvaluationOutcome {
                placements: vec![Placement {
                    window: WindowId::new(4),
                    frame: Rect::new(1805, 45, 990, 1119).unwrap(),
                }],
                main_window: None,
                state: None,
            }),
        ));
        result = search.poll(&mut port, &state, &localizer);
        if result != SwapSearchResult::Waiting {
            break;
        }
    }
    assert!(matches!(result, SwapSearchResult::Found(_)), "{result:?}");
    assert_eq!(state, original);
    let SwapSearchResult::Found(choice) = result else {
        unreachable!()
    };
    let plan = tessera_core::layout::SwapSearchPlan::new(&state, &refusal, Vec::new()).unwrap();
    let accepted = plan.candidate(&choice).unwrap();
    let inverse = plan
        .witness
        .inverse(&accepted, [WindowId::new(4), WindowId::new(5)]);
    let restored = inverse.restore(&accepted).unwrap();
    assert_eq!(
        restored.window(WindowId::new(4)).unwrap().output(),
        OutputId::new(0)
    );
    assert_eq!(restored.window(WindowId::new(5)).unwrap().output(), other);
    assert_eq!(restored.custom_layout_key(Some(other)), Some("other"));
}

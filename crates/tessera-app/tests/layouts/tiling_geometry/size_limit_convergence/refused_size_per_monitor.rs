// SPDX-License-Identifier: GPL-3.0-or-later
//! The size a window refused is judged by the layout of its own monitor. The monitor that has
//! the focus, which may have another kind of layout, changes nothing.

use rstest::rstest;
use tessera_app::{EvaluationOutcome, LayoutResult};
use tessera_app_test_support::{FakeCustomLayouts, LayoutAnswers};
use tessera_core::ArrangementMode;
use tessera_core::layout::Placement;
use tessera_ui::tray::TrayAction;

use super::readmission::edit;
use super::*;

/// The window on B that refuses a frame; window 4 is beside it, and 1 and 2 are on A.
const REFUSING: WindowId = WindowId::new(3);

pub(super) fn focus(fx: &mut Fixture, window: u64) {
    edit(fx, |inventory| {
        inventory.active_window = Some(WindowId::new(window));
    });
    fx.handle(Input::Tick).unwrap();
}

/// Two windows on each monitor, a layout for each monitor, and `spiral` on the monitor of the
/// window `on`.
pub(super) fn custom_on_the_monitor_of(on: u64) -> (Fixture, LayoutAnswers) {
    custom_desk(on, "float")
}

fn custom_desk(on: u64, policy: &str) -> (Fixture, LayoutAnswers) {
    let mut inventory = snapshot();
    inventory.windows[2].frame = rect(1000, 0, 500, 800);
    inventory
        .windows
        .push(window(4, SCREEN_B, rect(1500, 0, 500, 800)));
    let config =
        format!("layouts: [column, row]\nfloat-small-windows: false\noverflow-policy: {policy}\n");
    let mut fx = fixture_with(&config, Some(inventory));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .unwrap();
    let answers = LayoutAnswers::default();
    let layouts = FakeCustomLayouts::with_scripts(&[("spiral", "x")])
        .answered_by(&answers)
        .trial_answered_by(&answers);
    fx.session.install_custom_layouts(Box::new(layouts));
    focus(&mut fx, on);
    fx.handle(Input::Tray(TrayAction::SelectCustomLayout("spiral".into())))
        .unwrap();
    (fx, answers)
}

fn floats(fx: &Fixture) -> bool {
    fx.session.state().window(REFUSING).unwrap().is_floating()
}

/// The script gives 300 pixels and the window refuses them. The built-in layout would give 500,
/// which is no larger space that opened: the window stays out of the tiling.
#[rstest]
#[case::focus_on_its_own_monitor(3)]
#[case::focus_on_the_other_monitor(1)]
fn a_window_that_refused_a_frame_of_the_script_does_not_flap(#[case] focused: u64) {
    let (mut fx, answers) = custom_on_the_monitor_of(3);
    declare(&fx, &[(REFUSING.raw(), 450)]);
    fx.shared.min_widths.lock().unwrap().insert(REFUSING, 450);
    let given = rect(1000, 0, 300, 800);
    let b = output_id(&fx.session, "B");
    let placement = Placement {
        window: REFUSING,
        frame: given,
    };
    let outcome = EvaluationOutcome {
        main_window: None,
        placements: vec![placement],
        state: None,
    };
    answers
        .lock()
        .unwrap()
        .push((b, LayoutResult::Done(outcome)));
    focus(&mut fx, focused);
    for pass in 0..3 {
        fx.handle(Input::Tick).unwrap();
        fx.handle(Input::Command(Command::ReevaluateWindows))
            .unwrap();
        assert!(floats(&fx), "pass {pass}");
    }
    for _ in 0..3 {
        fx.handle(Input::Command(Command::ReevaluateWindows))
            .unwrap();
        answers.lock().unwrap().push((
            b,
            LayoutResult::Done(EvaluationOutcome {
                main_window: None,
                placements: vec![Placement {
                    window: REFUSING,
                    frame: rect(1000, 0, 500, 800),
                }],
                state: None,
            }),
        ));
        settle(&mut fx);
        assert!(floats(&fx), "a candidate must also place the existing tile");
    }
    let fit = rect(1000, 0, 500, 800);
    for _ in 0..3 {
        if !floats(&fx) {
            break;
        }
        fx.handle(Input::Command(Command::ReevaluateWindows))
            .unwrap();
        answers.lock().unwrap().push((
            b,
            LayoutResult::Done(EvaluationOutcome {
                main_window: None,
                placements: vec![
                    Placement {
                        window: REFUSING,
                        frame: fit,
                    },
                    Placement {
                        window: WindowId::new(4),
                        frame: rect(1500, 0, 500, 800),
                    },
                ],
                state: None,
            }),
        ));
        settle(&mut fx);
    }
    assert!(!floats(&fx), "the current scripted slot now fits");
    assert_eq!(frames(&fx)[2], fit);
}

/// A minimum width explains the refusal, so no slot counts as refused: the window returns as
/// soon as its slot is as wide as that minimum.
#[rstest]
#[case::focus_on_its_own_monitor(3)]
#[case::focus_on_the_other_monitor(1)]
fn a_window_returns_to_a_built_in_layout_when_its_minimum_fits(#[case] focused: u64) {
    let (mut fx, _answers) = custom_on_the_monitor_of(1);
    focus(&mut fx, focused);
    fx.shared.min_widths.lock().unwrap().insert(REFUSING, 700);
    let b = output_id(&fx.session, "B");
    for (ratio, waits) in [(0.4, true), (0.7, false)] {
        fx.handle(Input::Command(Command::OnOutput {
            output: b,
            command: Box::new(Command::SetMainPaneRatio(ratio)),
        }))
        .unwrap();
        settle(&mut fx);
        assert_eq!(floats(&fx), waits, "{ratio}: {:?}", fx.take_feedback());
    }
}

#[test]
fn swap_offer_undo_rejects_script_replacement_during_preflight() {
    let (mut fx, answers) = custom_on_the_monitor_of(3);
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    let answer = |first, width| {
        LayoutResult::Done(EvaluationOutcome {
            main_window: None,
            placements: vec![
                Placement {
                    window: first,
                    frame: rect(1000, 0, width, 800),
                },
                Placement {
                    window: WindowId::new(4),
                    frame: rect(1500, 0, 500, 800),
                },
            ],
            state: None,
        })
    };
    answers.lock().unwrap().push((b, answer(REFUSING, 500)));
    declare(&fx, &[(1, 450)]);
    settle(&mut fx);
    for _ in 0..3 {
        if fx.session.pending_custom_layouts() == 0 {
            break;
        }
        answers.lock().unwrap().push((b, answer(REFUSING, 500)));
        settle(&mut fx);
    }
    fx.handle(Input::Command(Command::SwapWindows {
        left: WindowId::new(1),
        right: REFUSING,
    }))
    .unwrap();
    answers
        .lock()
        .unwrap()
        .push((b, answer(WindowId::new(1), 300)));
    settle(&mut fx);
    for _ in 0..tessera_core::layout::LayoutId::ALL.len() + 1 {
        if fx.session.pending_custom_layouts() == 0 {
            break;
        }
        answers
            .lock()
            .unwrap()
            .push((b, answer(WindowId::new(1), 500)));
        settle(&mut fx);
    }
    let offer = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap();
    fx.handle(Input::Action(format!("swap-offer-accept:{}", offer.id)))
        .unwrap();
    settle(&mut fx);
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .output(),
        b
    );
    assert_eq!(fx.session.state().window(REFUSING).unwrap().output(), a);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_some()
    );
    let accepted = frames(&fx);
    fx.handle(Input::Action(format!("swap-offer-undo:{}", offer.id)))
        .unwrap();
    assert!(
        fx.session.pending_custom_layouts() > 0,
        "undo must re-evaluate the old script"
    );
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral",
            "changed source",
        )])));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .output(),
        b
    );
    assert_eq!(fx.session.state().window(REFUSING).unwrap().output(), a);
    assert_eq!(frames(&fx), accepted);
}
#[rstest]
#[case::current(false)]
#[case::stale(true)]
fn suspended_script_stays_inactive_through_swap_button_and_undo(#[case] stale: bool) {
    use tessera_ui::preferences::SwapAnswer;
    let (mut fx, _) = custom_on_the_monitor_of(3);
    let b = output_id(&fx.session, "B");
    fx.session
        .with_feature_access(tessera_app_test_support::harness::free());
    declare(&fx, &[(1, 650), (4, 500)]);
    fx.push_event(tessera_backend::BackendEvent::WindowMetadataChanged(
        WindowId::new(1),
    ));
    fx.push_event(tessera_backend::BackendEvent::WindowMetadataChanged(
        WindowId::new(4),
    ));
    settle(&mut fx);
    assert_eq!(
        fx.session.state().custom_layout_key(Some(b)),
        Some("spiral")
    );
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    let mut before = frames(&fx);
    let a = output_id(&fx.session, "A");
    let handled = fx.session.handle(Input::Command(Command::SwapWindows {
        left: WindowId::new(1),
        right: REFUSING,
    }));
    settle(&mut fx);
    let mut offer = fx
        .session
        .swap_search_outcome()
        .unwrap_or_else(|| {
            panic!(
                "native fallback offer: result={:?}, feedback={:?}",
                handled.result, handled.feedback
            )
        })
        .id
        .clone();
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    if stale {
        fx.handle(Input::Command(Command::OnOutput {
            output: a,
            command: Box::new(Command::SetMainPaneRatio(0.6)),
        }))
        .unwrap();
        before = frames(&fx);
        fx.handle(Input::Tray(TrayAction::AnswerSwap {
            id: offer.clone(),
            answer: SwapAnswer::Apply,
        }))
        .unwrap();
        assert_eq!(fx.session.pending_custom_layouts(), 0);
        let fresh = fx
            .session
            .swap_search_outcome()
            .expect("refreshed offer")
            .id
            .clone();
        assert_ne!(fresh, offer);
        offer = fresh;
    }
    fx.handle(Input::Tray(TrayAction::AnswerSwap {
        id: offer.clone(),
        answer: SwapAnswer::Apply,
    }))
    .unwrap();
    settle(&mut fx);
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .output(),
        b
    );
    assert_eq!(fx.session.state().window(REFUSING).unwrap().output(), a);
    let undo = tessera_app::wiring::preferences_model(&fx.session)
        .swap_undo
        .expect("undo");
    fx.handle(Input::Tray(TrayAction::AnswerSwap {
        id: undo.id,
        answer: SwapAnswer::Undo,
    }))
    .unwrap();
    settle(&mut fx);
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .output(),
        a
    );
    assert_eq!(fx.session.state().window(REFUSING).unwrap().output(), b);
    assert_eq!(frames(&fx), before);
    assert_eq!(
        fx.session.state().custom_layout_key(Some(b)),
        Some("spiral")
    );
}

#[test]
fn suspended_script_is_not_evaluated_by_cli_swap() {
    use tessera_app::control::{ControlJob, PendingOps};
    use tessera_control::{CONFIRM_DEADLINE, LocalRequest, Request, Response};
    let (mut fx, _) = custom_on_the_monitor_of(3);
    let b = output_id(&fx.session, "B");
    fx.session
        .with_feature_access(tessera_app_test_support::harness::free());
    settle(&mut fx);
    focus(&mut fx, 4);
    let (reply, mut receiver) = tokio::sync::oneshot::channel();
    let mut pending = PendingOps::default();
    let now = std::time::Instant::now();
    pending.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Local(LocalRequest::RunAction("swap-main".into())),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        now,
    );
    settle(&mut fx);
    pending.evaluate(&fx.session, now + CONFIRM_DEADLINE);
    let Ok(Response::Json(result)) = receiver.try_recv() else {
        panic!("expected CLI response")
    };
    assert_eq!(result["ok"], true);
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    assert_eq!(
        fx.session.state().custom_layout_key(Some(b)),
        Some("spiral")
    );
}

#[rstest]
#[case::feasible(500, false, true)]
#[case::undersized(300, false, false)]
#[case::stale(500, true, false)]
fn an_exchange_waits_for_the_script_on_the_destination(
    #[case] width: u32,
    #[case] stale: bool,
    #[case] accepted: bool,
) {
    let (mut fx, answers) = custom_on_the_monitor_of(3);
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    let left = WindowId::new(1);
    let neighbour = WindowId::new(4);
    let answer = |first, width| {
        LayoutResult::Done(EvaluationOutcome {
            main_window: None,
            placements: vec![
                Placement {
                    window: first,
                    frame: rect(1000, 0, width, 800),
                },
                Placement {
                    window: neighbour,
                    frame: rect(1500, 0, 500, 800),
                },
            ],
            state: None,
        })
    };
    answers.lock().unwrap().push((b, answer(REFUSING, 500)));
    declare(&fx, &[(1, 450)]);
    settle(&mut fx);
    for _ in 0..3 {
        if fx.session.pending_custom_layouts() == 0 {
            break;
        }
        answers.lock().unwrap().push((b, answer(REFUSING, 500)));
        settle(&mut fx);
    }
    assert_eq!(
        fx.session.pending_custom_layouts(),
        0,
        "baseline script did not settle"
    );
    let before = frames(&fx);
    fx.handle(Input::Command(Command::SwapWindows {
        left,
        right: REFUSING,
    }))
    .unwrap();
    assert_eq!(fx.session.state().window(left).unwrap().output(), a);
    assert_eq!(fx.session.state().window(REFUSING).unwrap().output(), b);
    assert_eq!(frames(&fx), before);
    if stale {
        focus(&mut fx, 2);
    }
    answers.lock().unwrap().push((b, answer(left, width)));
    settle(&mut fx);
    assert_eq!(
        fx.session.state().window(left).unwrap().output(),
        if accepted { b } else { a },
        "feedback: {:?}; backend: {:?}",
        fx.take_feedback(),
        fx.shared.take()
    );
    assert_eq!(
        fx.session.state().window(REFUSING).unwrap().output(),
        if accepted { a } else { b }
    );
    if !accepted && !stale {
        assert_eq!(frames(&fx), before);
        assert!(
            fx.session.pending_custom_layouts() > 0,
            "a refused swap should search custom alternatives"
        );
        for _ in 0..tessera_core::layout::LayoutId::ALL.len() + 1 {
            if fx.session.pending_custom_layouts() == 0 {
                break;
            }
            answers.lock().unwrap().push((b, answer(left, 500)));
            settle(&mut fx);
        }
        assert_eq!(
            fx.session.pending_custom_layouts(),
            0,
            "the search consumes its answer"
        );
        assert!(
            matches!(
                fx.session
                    .swap_search_outcome()
                    .map(|outcome| &outcome.result),
                Some(tessera_core::layout::SwapSearchResult::Found(_))
            ),
            "the refusal receives a fitting alternative: {:?}",
            fx.session.swap_search_outcome()
        );
        assert_eq!(frames(&fx), before, "searching must not move windows");
    }
}

#[rstest]
#[case::refused(false, 300, false)]
#[case::stale(true, 300, false)]
#[case::succeeded(false, 500, true)]
fn swap_offer_copy_cli_waits_for_script_refusal_without_a_notice(
    #[case] stale: bool,
    #[case] width: u32,
    #[case] accepted: bool,
) {
    use tessera_app::control::{ControlJob, PendingOps};
    use tessera_control::{CONFIRM_DEADLINE, LocalRequest, Request, Response};
    let (mut fx, answers) = custom_on_the_monitor_of(3);
    let b = output_id(&fx.session, "B");
    let answer = |first, width, second| {
        LayoutResult::Done(EvaluationOutcome {
            main_window: None,
            placements: vec![
                Placement {
                    window: WindowId::new(first),
                    frame: rect(1000, 0, width, 800),
                },
                Placement {
                    window: WindowId::new(second),
                    frame: rect(1500, 0, 500, 800),
                },
            ],
            state: None,
        })
    };
    answers.lock().unwrap().push((b, answer(3, 500, 4)));
    declare(&fx, &[(4, 450)]);
    settle(&mut fx);
    for _ in 0..3 {
        if fx.session.pending_custom_layouts() == 0 {
            break;
        }
        answers.lock().unwrap().push((b, answer(3, 500, 4)));
        settle(&mut fx);
    }
    focus(&mut fx, 4);
    fx.take_feedback();
    let (reply, mut receiver) = tokio::sync::oneshot::channel();
    let mut pending = PendingOps::default();
    let now = std::time::Instant::now();
    pending.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Local(LocalRequest::RunAction("swap-main".into())),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        now,
    );
    assert!(
        receiver.try_recv().is_err(),
        "the CLI must wait for the script"
    );
    if stale {
        focus(&mut fx, 3);
        fx.take_feedback();
    }
    answers.lock().unwrap().push((b, answer(4, width, 3)));
    settle(&mut fx);
    pending.evaluate(&fx.session, now);
    let Response::Json(result) = receiver.try_recv().unwrap() else {
        panic!("expected a local response")
    };
    assert_eq!(result["ok"], accepted);
    if stale {
        assert_eq!(
            result["error_id"],
            tessera_app::message_ids::COMMAND_UNAVAILABLE.as_str()
        );
    } else if !accepted {
        assert!(result["error"].as_str().unwrap().contains("does not fit"));
    }
    assert!(fx.take_feedback().is_empty());
}
#[test]
fn swap_offer_copy_agent_gets_script_refusal_without_a_notice() {
    use tessera_app::control::{ControlJob, PendingOps};
    use tessera_control::{AgentRequest, CONFIRM_DEADLINE, Request, Response};
    use tessera_core::mcp::Outcome;
    let (mut fx, answers) = custom_on_the_monitor_of(3);
    let b = output_id(&fx.session, "B");
    let answer = |first, width| {
        LayoutResult::Done(EvaluationOutcome {
            main_window: None,
            placements: vec![
                Placement {
                    window: WindowId::new(first),
                    frame: rect(1000, 0, width, 800),
                },
                Placement {
                    window: WindowId::new(4),
                    frame: rect(1500, 0, 500, 800),
                },
            ],
            state: None,
        })
    };
    answers.lock().unwrap().push((b, answer(3, 500)));
    declare(&fx, &[(1, 450)]);
    settle(&mut fx);
    for _ in 0..3 {
        if fx.session.pending_custom_layouts() == 0 {
            break;
        }
        answers.lock().unwrap().push((b, answer(3, 500)));
        settle(&mut fx);
    }
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    fx.take_feedback();
    let (reply, mut receiver) = tokio::sync::oneshot::channel();
    let mut pending = PendingOps::default();
    let now = std::time::Instant::now();
    pending.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(AgentRequest::Mutate {
                tool: "swap_windows",
                command: Command::SwapWindows {
                    left: WindowId::new(1),
                    right: REFUSING,
                },
            }),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        now,
    );
    answers.lock().unwrap().push((b, answer(1, 300)));
    settle(&mut fx);
    pending.evaluate(&fx.session, now + CONFIRM_DEADLINE);
    let Response::Mutation(
        Outcome::Rejected {
            detail: Some(text), ..
        },
        _,
    ) = receiver.try_recv().unwrap()
    else {
        panic!("expected a refused swap");
    };
    assert!(text.contains("does not fit"), "{text}");
    assert!(fx.take_feedback().is_empty());
}
#[test]
fn overflow_waits_for_the_real_slot_on_a_scripted_output() {
    scripted_overflow(false);
}

#[test]
fn a_failed_overflow_script_does_not_float_or_move_the_source_window() {
    scripted_overflow(true);
}

fn scripted_overflow(fail: bool) {
    let (mut fx, answers) = custom_desk(3, "move-to-output");
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    let waiting = WindowId::new(1);
    let answer = |slots: &[(u64, i32, u32)]| {
        LayoutResult::Done(EvaluationOutcome {
            main_window: None,
            placements: slots
                .iter()
                .map(|&(id, x, width)| Placement {
                    window: WindowId::new(id),
                    frame: rect(x, 0, width, 800),
                })
                .collect(),
            state: None,
        })
    };
    answers
        .lock()
        .unwrap()
        .push((b, answer(&[(3, 1000, 500), (4, 1500, 500)])));
    settle(&mut fx);
    declare(&fx, &[(1, 700), (2, 500)]);
    settle(&mut fx);
    let window = fx.session.state().window(waiting).unwrap();
    assert_eq!(window.output(), a);
    assert!(!window.is_floating());
    if fail {
        for _ in 0..3 {
            answers.lock().unwrap().push((
                b,
                LayoutResult::Failed {
                    feedback: "no result".into(),
                },
            ));
            settle(&mut fx);
        }
        let window = fx.session.state().window(waiting).unwrap();
        assert_eq!(window.output(), a);
        assert!(!window.is_floating());
        return;
    }
    for _ in 0..3 {
        if fx.session.state().window(waiting).unwrap().output() == b {
            break;
        }
        answers
            .lock()
            .unwrap()
            .push((b, answer(&[(1, 1000, 700), (3, 1700, 150), (4, 1850, 150)])));
        settle(&mut fx);
    }
    assert_eq!(fx.session.state().window(waiting).unwrap().output(), b);
}

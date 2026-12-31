// SPDX-License-Identifier: GPL-3.0-or-later
//! A control job is checked against the live grants when the session runs it:
//! a mutation runs only with a grant the session still permits, and the check
//! is the one the listener hands in, never one the job carries.

use std::cell::RefCell;
use std::time::Instant;

use tessera_app::control::ControlJob;
use tessera_app::control::PendingOps;
use tessera_app::wiring::{App, Input, preferences_model};
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::{
    CONFIG, Fixture, SCREEN_A, fixture_with, off_plan_frame, snapshot,
};
use tessera_control::{CONFIRM_DEADLINE, Request, Response};
use tessera_core::commands::Command;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::mcp::{Basis, Outcome, RejectCode, UnconfirmedReason};
use tessera_core::model::{ArrangementMode, OutputId};
use tessera_settings::McpMode;
use tessera_ui::preferences::PreferencesChange;
use tokio::sync::oneshot;

/// The two outputs of the fake inventory, by position.
const A: OutputId = OutputId::new(0);
const B: OutputId = OutputId::new(1);

fn run(permits: &dyn Fn(&str) -> bool) -> Response {
    run_request(
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: "focus_main",
            command: Command::FocusMain,
        }),
        permits,
    )
}

fn run_request(request: Request, permits: &dyn Fn(&str) -> bool) -> Response {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let (reply, mut receiver) = oneshot::channel();
    PendingOps::default().submit(
        &mut fx.session,
        permits,
        ControlJob {
            number: None,
            request,
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    receiver.try_recv().unwrap_or(Response::Unavailable)
}

fn denied(response: &Response) -> bool {
    matches!(
        response,
        Response::Mutation(
            Outcome::Rejected {
                code: RejectCode::PolicyDenied,
                ..
            },
            _
        )
    )
}

#[test]
fn a_mutation_is_checked_against_the_live_grants_by_its_grant_name() {
    let asked = RefCell::new(Vec::new());
    let response = run(&|name| {
        asked.borrow_mut().push(name.to_owned());
        false
    });
    assert!(denied(&response));
    assert_eq!(asked.into_inner(), vec!["focus_main".to_owned()]);
}

#[test]
fn a_mutation_with_a_permitted_grant_runs() {
    assert!(!denied(&run(&|name| name == "focus_main")));
}

#[rstest::rstest]
#[case::batch_alone(&["apply_batch"], true)]
#[case::one_tool_of_the_batch(&["apply_batch", "focus_main"], true)]
#[case::every_tool_of_the_batch(&["apply_batch", "focus_main", "select_layout"], false)]
fn a_batch_runs_only_with_a_live_grant_for_each_tool(
    #[case] granted: &[&str],
    #[case] refused: bool,
) {
    let steps = vec![
        ("focus_main", Command::FocusMain),
        ("select_layout", Command::SelectLayout(LayoutId::Wide)),
    ];
    let response = run_request(
        Request::Agent(tessera_control::AgentRequest::MutateBatch(steps)),
        &|name| granted.contains(&name),
    );
    assert_eq!(denied(&response), refused, "{response:?}");
}

/// An agent's change leaves one arrangement the agents page can put back, and the page's
/// model counts it until the undo spends it.
#[test]
fn an_agent_change_is_counted_for_the_agents_page_until_undone() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let (reply, _receiver) = oneshot::channel();
    ops.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: "cycle_layout",
                command: Command::CycleLayout { forward: true },
            }),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    assert!(ops.last_arrangement_snapshot().is_some());
    assert!(matches!(
        preferences_model(&fx.session).general.agent_undo,
        tessera_core::mcp::activity::AgentUndo::Ready(_)
    ));
    ops.undo_last_arrangement(&mut fx.session);
    assert!(!matches!(
        preferences_model(&fx.session).general.agent_undo,
        tessera_core::mcp::activity::AgentUndo::Ready(_)
    ));
}

/// Taking the control away from agents is the first reaction to a bad change: it leaves the
/// change undoable, and the undo runs without any grant.
#[test]
fn stopping_agents_keeps_the_undo_of_their_last_change() {
    let mut fx = fixture_with(
        &format!("mcp-enabled: true\nmcp-mode: control\ntiling-enabled: false\n{CONFIG}"),
        Some(snapshot()),
    );
    let mut ops = PendingOps::default();
    let count = |session: &App| session.state().effective(None).options.main_pane_count;
    let before = count(&fx.session);
    let (reply, _receiver) = oneshot::channel();
    ops.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: "set_main_pane_count",
                command: Command::SetMainPaneCount(before + 1),
            }),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    assert_eq!(count(&fx.session), before + 1);

    for change in [
        PreferencesChange::SetMcpPermissions {
            mode: McpMode::ReadOnly,
            tools: vec![],
        },
        PreferencesChange::SetMcpEnabled(false),
        PreferencesChange::UndoLastAgentAction,
    ] {
        assert!(matches!(
            preferences_model(&fx.session).general.agent_undo,
            tessera_core::mcp::activity::AgentUndo::Ready(_)
        ));
        fx.session
            .handle(Input::Preferences(change))
            .result
            .unwrap();
    }
    assert!(fx.session.take_undo_agent_request());
    ops.undo_last_arrangement(&mut fx.session);
    assert_eq!(count(&fx.session), before);
    assert!(!matches!(
        preferences_model(&fx.session).general.agent_undo,
        tessera_core::mcp::activity::AgentUndo::Ready(_)
    ));
}

/// With tiling off a layout choice moves no window, and it is still a change.
#[test]
fn a_change_that_moves_no_window_is_kept_and_only_its_repeat_is_no_change() {
    let mut fx = fixture_with(
        &format!("tiling-enabled: false\n{CONFIG}"),
        Some(snapshot()),
    );
    let mut ops = PendingOps::default();
    let mut submit = |request| {
        let (reply, mut receiver) = oneshot::channel();
        ops.submit(
            &mut fx.session,
            &|_| true,
            ControlJob {
                number: None,
                request,
                deadline: CONFIRM_DEADLINE,
                reply,
            },
            Instant::now(),
        );
        (
            fx.session.state().effective(None).options.main_pane_count,
            receiver.try_recv().ok(),
        )
    };
    let two = || Command::SetMainPaneCount(2);

    assert_eq!(
        submit(Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: "focus_main",
            command: two()
        })),
        (2, None)
    );
    let (count, answer) = submit(Request::Agent(tessera_control::AgentRequest::Mutate {
        tool: "focus_main",
        command: two(),
    }));
    assert_eq!(count, 2);
    assert!(
        matches!(answer, Some(Response::Mutation(Outcome::NoChange, _))),
        "{answer:?}"
    );
    let three = Request::Agent(tessera_control::AgentRequest::MutateBatch(vec![(
        "set_main_count",
        Command::SetMainPaneCount(3),
    )]));
    assert_eq!(submit(three), (3, None));
}

/// This build has no handler for presets: the answer names the reason.
#[test]
fn a_command_this_build_does_not_run_is_unavailable_with_the_reason() {
    let response = run_request(
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: "save_preset",
            command: Command::SavePreset("desk".to_owned()),
        }),
        &|_| true,
    );
    assert!(
        matches!(
            &response,
            Response::Mutation(
                Outcome::Rejected {
                    code: RejectCode::Unavailable,
                    detail: Some(reason),
                },
                _
            ) if !reason.is_empty()
        ),
        "{response:?}"
    );
}

#[test]
fn restore_waits_and_restores_count_and_failed_batch_is_atomic() {
    let mut fx = fixture_with(
        &format!("tiling-enabled: false\n{CONFIG}"),
        Some(snapshot()),
    );
    let mut ops = PendingOps::default();
    let mut send = |session: &mut tessera_app::wiring::App, request| {
        let (reply, receiver) = oneshot::channel();
        ops.submit(
            session,
            &|_| true,
            ControlJob {
                number: None,
                request,
                deadline: CONFIRM_DEADLINE,
                reply,
            },
            Instant::now(),
        );
        receiver
    };
    for command in [
        Command::SetMainPaneRatio(0.71),
        Command::SelectLayout(LayoutId::Wide),
        Command::SetLayoutMemory(tessera_core::LayoutMemory::Global),
    ] {
        let before = fx.session.state().clone();
        assert!(
            send(
                &mut fx.session,
                Request::Agent(tessera_control::AgentRequest::Mutate {
                    tool: "focus_main",
                    command
                })
            )
            .try_recv()
            .is_err()
        );
        assert!(&before != fx.session.state());
    }
    let before = fx.session.state().clone();
    let mut failed = send(
        &mut fx.session,
        Request::Agent(tessera_control::AgentRequest::MutateBatch(vec![
            ("ratio", Command::SetMainPaneRatio(0.62)),
            ("count", Command::SetMainPaneCount(4)),
            ("count", Command::SetMainPaneCount(0)),
        ])),
    );
    assert!(matches!(
        failed.try_recv(),
        Ok(Response::Mutation(Outcome::Rejected { .. }, _))
    ));
    assert_eq!(&before, fx.session.state());
    let _pending = send(
        &mut fx.session,
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: "set_main_count",
            command: Command::SetMainPaneCount(3),
        }),
    );
    let mut restored = send(
        &mut fx.session,
        Request::Agent(tessera_control::AgentRequest::RestoreLastArrangement),
    );
    assert_eq!(
        fx.session
            .state()
            .effective(fx.session.state().command_output())
            .options
            .main_pane_count,
        before
            .effective(before.command_output())
            .options
            .main_pane_count
    );
    assert!(matches!(
        restored.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
}

#[test]
fn denied_batch_never_applies_its_first_command() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let before = fx.session.state().clone();
    let (reply, mut receiver) = oneshot::channel();
    PendingOps::default().submit(
        &mut fx.session,
        &|name| name != "select_layout",
        ControlJob {
            number: None,
            request: Request::Agent(tessera_control::AgentRequest::MutateBatch(vec![
                ("set_main_count", Command::SetMainPaneCount(4)),
                ("select_layout", Command::SelectLayout(LayoutId::Wide)),
            ])),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    assert!(denied(&receiver.try_recv().unwrap()));
    assert_eq!(fx.session.state(), &before);
}

/// A session with two monitors, the second without a window, and what `select_layout` answers
/// for the one it names; `None` while the change waits for its observation.
fn select_wide_on(arrangement: ArrangementMode, output: OutputId) -> (Fixture, Option<Response>) {
    let mut inventory = snapshot();
    inventory
        .windows
        .retain(|window| window.output == Some(SCREEN_A));
    let mut fx = fixture_with(CONFIG, Some(inventory));
    fx.session
        .handle(Input::Command(Command::SelectArrangement(arrangement)))
        .result
        .unwrap();
    let (reply, mut receiver) = oneshot::channel();
    PendingOps::default().submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: "select_layout",
                command: Command::OnOutput {
                    output,
                    command: Box::new(Command::SelectLayout(LayoutId::Wide)),
                },
            }),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    (fx, receiver.try_recv().ok())
}

fn layouts(fx: &Fixture) -> [Option<LayoutId>; 2] {
    let state = fx.session.state();
    [A, B].map(|output| {
        state
            .layouts()
            .get(&state.layout_slot(Some(output)))
            .map(|slot| slot.layout())
    })
}

#[test]
fn an_agent_changes_the_monitor_it_names_and_no_other() {
    let (fx, answer) = select_wide_on(ArrangementMode::IndependentPerOutput, B);
    assert_eq!(answer, None);
    let [focused, named] = layouts(&fx);
    assert_eq!(named, Some(LayoutId::Wide));
    assert_ne!(focused, Some(LayoutId::Wide));
}

#[rstest::rstest]
#[case::absent_monitor(
    ArrangementMode::IndependentPerOutput,
    OutputId::new(99),
    RejectCode::UnknownOutput
)]
#[case::one_layout_for_all(ArrangementMode::Shared, B, RejectCode::InvalidArgument)]
fn a_monitor_that_cannot_change_alone_is_refused_with_the_reason(
    #[case] arrangement: ArrangementMode,
    #[case] output: OutputId,
    #[case] expected: RejectCode,
) {
    let (fx, answer) = select_wide_on(arrangement, output);
    let Some(Response::Mutation(Outcome::Rejected { code, detail }, _)) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(code, expected);
    let detail = detail.expect("the reason");
    if expected == RejectCode::UnknownOutput {
        for known in [A, B] {
            assert!(detail.contains(&known.raw().to_string()), "{detail}");
        }
    }
    assert!(!layouts(&fx).contains(&Some(LayoutId::Wide)));
}

/// A window of the second monitor keeps a size of its own. It says nothing about a change of
/// the first monitor, and it is the reason when the change is on its own monitor.
#[rstest::rstest]
#[case::on_the_other_monitor(A, Outcome::Confirmed { basis: Basis::Backend })]
#[case::on_the_changed_monitor(
    B,
    Outcome::Unconfirmed {
        reason: UnconfirmedReason::Divergence,
        windows: vec![WindowId::new(3)], detail: None
    }
)]
fn a_window_that_keeps_its_size_counts_only_on_the_changed_monitor(
    #[case] output: OutputId,
    #[case] expected: Outcome,
) {
    let mut inventory = snapshot();
    inventory.windows[2].frame = off_plan_frame();
    inventory.windows[2].client = off_plan_frame();
    let mut fx = fixture_with(CONFIG, Some(inventory));
    fx.every_window_goes_back();
    fx.session
        .handle(Input::Command(Command::SelectArrangement(
            ArrangementMode::IndependentPerOutput,
        )))
        .result
        .unwrap();

    let mut ops = PendingOps::default();
    let (reply, mut receiver) = oneshot::channel();
    let asked = Instant::now();
    ops.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: "select_layout",
                command: Command::OnOutput {
                    output,
                    command: Box::new(Command::SelectLayout(LayoutId::Wide)),
                },
            }),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        asked,
    );
    arrange_first_monitor(&fx);
    fx.tick();
    let off_plan: Vec<_> = fx.session.divergences().iter().map(|d| d.window).collect();
    assert_eq!(off_plan, [WindowId::new(3)]);
    ops.evaluate(&fx.session, asked + CONFIRM_DEADLINE);
    let Ok(Response::Mutation(outcome, _)) = receiver.try_recv() else {
        panic!("no answer at the deadline");
    };
    assert_eq!(outcome, expected);
}

/// The undo puts back the layout, the size and the count of the monitor the agent named, not of
/// the one with the focus.
#[test]
fn an_undo_puts_back_the_monitor_the_agent_named() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    fx.session
        .handle(Input::Command(Command::SelectArrangement(
            ArrangementMode::IndependentPerOutput,
        )))
        .result
        .unwrap();
    let slots = |fx: &Fixture| {
        let state = fx.session.state();
        [A, B].map(|output| {
            state
                .layouts()
                .get(&state.layout_slot(Some(output)))
                .cloned()
        })
    };
    let before = slots(&fx);
    let on_b = |command| Command::OnOutput {
        output: B,
        command: Box::new(command),
    };
    let mut ops = PendingOps::default();
    let (reply, _receiver) = oneshot::channel();
    ops.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(tessera_control::AgentRequest::MutateBatch(vec![
                ("select_layout", on_b(Command::SelectLayout(LayoutId::Wide))),
                ("set_main_ratio", on_b(Command::SetMainPaneRatio(0.7))),
                ("set_main_count", on_b(Command::SetMainPaneCount(3))),
            ])),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        Instant::now(),
    );
    let [focused, named] = slots(&fx);
    assert_eq!(focused, before[0]);
    let named = named.expect("the monitor has a layout");
    assert_eq!(
        (
            named.layout(),
            named.options.main_pane_ratio,
            named.options.main_pane_count
        ),
        (LayoutId::Wide, 0.7, 3)
    );
    ops.undo_last_arrangement(&mut fx.session);
    assert_eq!(slots(&fx), before);
}

/// The windows of the first monitor go where the session asks.
fn arrange_first_monitor(fx: &Fixture) {
    for placement in fx.session.state().placements_for_output(A).unwrap() {
        let mut inventory = fx.shared.inventory.lock().unwrap();
        let window = inventory
            .iter_mut()
            .flat_map(|inventory| &mut inventory.windows)
            .find(|window| window.window == placement.window)
            .expect("a window of the inventory");
        window.frame = placement.frame;
        window.client = placement.frame;
    }
}

/// The minimum size of the preferences keeps the windows of a monitor in the tiling without
/// room, and no window can solve that by leaving. The value is stored and no window moves there:
/// the agent reads why, never that the change is confirmed.
#[rstest::rstest]
#[case::with_room(100, false)]
#[case::crowded(5000, true)]
fn a_size_change_is_confirmed_only_where_windows_can_show_it(
    #[case] minimum_width: u32,
    #[case] crowded: bool,
) {
    let config = format!("{CONFIG}window-minimum-width: {minimum_width}\n");
    let mut fx = fixture_with(&config, Some(snapshot()));
    fx.tick();
    assert_eq!(
        fx.session.state().tiled_window_ids(A).len(),
        2,
        "both tiled"
    );
    fx.shared.take();
    let mut ops = PendingOps::default();
    let (reply, mut receiver) = oneshot::channel();
    let asked = Instant::now();
    ops.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(tessera_control::AgentRequest::Mutate {
                tool: "set_main_ratio",
                command: Command::SetMainPaneRatio(0.7),
            }),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        asked,
    );
    assert_eq!(fx.shared.take().is_empty(), crowded, "what was asked");
    if !crowded {
        arrange_first_monitor(&fx);
    }
    fx.tick();

    ops.evaluate(&fx.session, asked);

    let answer = receiver.try_recv();
    let stored = matches!(
        &answer,
        Ok(Response::Mutation(
            Outcome::Unconfirmed {
                reason: UnconfirmedReason::Divergence,
                detail: Some(_),
                ..
            },
            _
        ))
    );
    let confirmed = matches!(
        &answer,
        Ok(Response::Mutation(Outcome::Confirmed { .. }, _))
    );
    assert_eq!((stored, confirmed), (crowded, !crowded), "{answer:?}");
}

#[test]
fn unsupported_workspace_actions_precede_validation_and_leave_the_batch_untouched() {
    use tessera_app_test_support::harness::FULL_X11_OPERATIONS;
    use tessera_backend::BackendOperation as Op;
    use tessera_control::AgentRequest;
    use tessera_core::{WorkspaceId, commands::WorkspaceTarget};
    let window = WindowId::new(1);
    for index in [0, 99] {
        let movement = Command::MoveWindowToWorkspace {
            window,
            workspace: WorkspaceId::new(index),
        };
        for (tool, command, facet) in [
            (
                "move_window_to_workspace",
                movement.clone(),
                Op::WindowWorkspaceMove,
            ),
            (
                "throw_focused_to_workspace",
                Command::ThrowWorkspace(WorkspaceTarget::Index(index)),
                Op::WindowWorkspaceMove,
            ),
            (
                "select_previous_workspace",
                Command::SelectPreviousWorkspace,
                Op::WorkspaceActivate,
            ),
            (
                "set_window_sticky",
                Command::SetWindowSticky {
                    window,
                    sticky: true,
                },
                Op::WindowSticky,
            ),
        ] {
            for request in [
                AgentRequest::Mutate {
                    tool,
                    command: command.clone(),
                },
                AgentRequest::MutateBatch(vec![
                    ("select_layout", Command::SelectLayout(LayoutId::Wide)),
                    (tool, command),
                ]),
            ] {
                let mut fx = fixture_with(CONFIG, Some(snapshot()));
                *fx.shared.declared.lock().unwrap() = Some(
                    FULL_X11_OPERATIONS
                        .without(Op::WindowWorkspaceMove)
                        .without(Op::WorkspaceActivate)
                        .without(Op::WorkspaceEnumerate)
                        .without(Op::WindowSticky),
                );
                let before = fx.session.state().clone();
                let (reply, mut receiver) = oneshot::channel();
                PendingOps::default().submit(
                    &mut fx.session,
                    &|_| true,
                    ControlJob {
                        number: None,
                        request: Request::Agent(request),
                        deadline: CONFIRM_DEADLINE,
                        reply,
                    },
                    Instant::now(),
                );
                let response = receiver.try_recv();
                assert!(
                    matches!(&response,Ok(Response::Mutation(Outcome::Unsupported {facet: name},_)) if name == facet.as_str()),
                    "{tool} {index}: {response:?}"
                );
                assert_eq!(fx.session.state(), &before);
            }
        }
        if index == 99 {
            let result = run_request(
                Request::Agent(AgentRequest::Mutate {
                    tool: "move_window_to_workspace",
                    command: movement,
                }),
                &|_| true,
            );
            assert!(
                matches!(
                    result,
                    Response::Mutation(
                        Outcome::Rejected {
                            code: RejectCode::InvalidWorkspace,
                            ..
                        },
                        _
                    )
                ),
                "{result:?}"
            );
        }
    }
}

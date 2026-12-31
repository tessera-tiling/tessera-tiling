// SPDX-License-Identifier: GPL-3.0-or-later
//! The undo of an agent action puts back what the action changed, on the workspace and the
//! monitor where it changed it, wherever the user is by then.

use std::time::Instant;

use tessera_app::control::{ControlJob, PendingOps};
use tessera_app::wiring::preferences_model;
use tessera_app_test_support::FakeCustomLayouts;
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::{
    Fixture, Input, execute_confirmed, fixture_with, free, output_id, rect, reopen, snapshot,
};
use tessera_control::{AgentRequest, CONFIRM_DEADLINE, Request, Response};
use tessera_core::geometry::Point;
use tessera_core::layout::LayoutId;
use tessera_core::mcp::{Basis, Outcome, RejectCode};
use tessera_core::model::{LayoutChoice, SlotLayout};
use tessera_core::{ArrangementMode, Command, WorkspaceId};
use tokio::sync::oneshot;

const TWO_MONITORS: &str = "\
layouts: [column, tall, wide, grid]
focus-follows-mouse: true
tessera-workspace-layouts:
  \"0\":
    layout: tall
    outputs:
      A: column
      B: { layout: wide, main-pane-ratio: 0.4 }
";

fn mutate(command: Command) -> Request {
    Request::Agent(AgentRequest::Mutate {
        tool: "agent",
        command,
    })
}

fn submit(fx: &mut Fixture, ops: &mut PendingOps, request: Request) -> oneshot::Receiver<Response> {
    let (reply, answer) = oneshot::channel();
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
    answer
}

/// The outcome of an undo that takes back all of the last agent step.
fn undo(fx: &mut Fixture, ops: &mut PendingOps) -> Outcome {
    let (outcome, in_part) = undo_answer(fx, ops);
    assert!(!in_part, "nothing was changed after the agent");
    outcome
}

/// How an undo ended, at once when it restores nothing, else after an observation, and
/// whether it left something that was changed after the agent.
fn undo_answer(fx: &mut Fixture, ops: &mut PendingOps) -> (Outcome, bool) {
    let mut answer = submit(
        fx,
        ops,
        Request::Agent(AgentRequest::RestoreLastArrangement),
    );
    let response = answer.try_recv().unwrap_or_else(|_| {
        // One tick can send the frames of the undo, and the next one sees them.
        for _ in 0..2 {
            fx.handle(Input::Tick).expect("the tick observes");
            ops.evaluate(&fx.session, Instant::now());
        }
        answer.try_recv().unwrap_or_else(|_| {
            // The fake can leave a window where it is: then the limit of the answer settles it.
            ops.evaluate(&fx.session, Instant::now() + CONFIRM_DEADLINE);
            answer.try_recv().expect("the limit settles the undo")
        })
    });
    match response {
        Response::Mutation(outcome, _) => (outcome, false),
        Response::UndoneInPart(outcome, _) => (outcome, true),
        other => panic!("an undo answers with an outcome: {other:?}"),
    }
}

const RESTORED: Outcome = Outcome::Confirmed {
    basis: Basis::Backend,
};

/// Each monitor has its own layout, the focus is on a window of A and the pointer on B.
fn pointer_on_b() -> (Fixture, PendingOps) {
    let mut fx = fixture_with(TWO_MONITORS, Some(snapshot()));
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .expect("the arrangement applies");
    point_at(&mut fx, "B");
    (fx, PendingOps::default())
}

fn point_at(fx: &mut Fixture, monitor: &str) {
    let x = if monitor == "A" { 500 } else { 1500 };
    *fx.shared.pointer.lock().unwrap() = Some(Point { x, y: 400 });
    fx.handle(Input::Tick).expect("the tick runs");
}

/// What `monitor` holds on `workspace`.
fn entry(fx: &Fixture, workspace: u32, monitor: &str) -> SlotLayout {
    fx.session
        .state()
        .stored_layout(
            Some(WorkspaceId::new(workspace)),
            Some(output_id(&fx.session, monitor)),
        )
        .unwrap()
        .clone()
}

#[test]
fn mcp_undo_keeps_the_layout_call_across_focus() {
    use tessera_core::mcp::activity::AgentUndo;
    let (mut fx, mut ops) = pointer_on_b();
    assert_eq!(undo(&mut fx, &mut ops), Outcome::NoChange);
    assert_eq!(
        preferences_model(&fx.session).general.agent_undo,
        AgentUndo::Empty
    );
    for (number, command) in [(7, Command::SetMainPaneRatio(0.7)), (8, Command::FocusMain)] {
        let (reply, _answer) = oneshot::channel();
        ops.submit(
            &mut fx.session,
            &|_| true,
            ControlJob {
                number: Some(number),
                request: mutate(command),
                deadline: CONFIRM_DEADLINE,
                reply,
            },
            Instant::now(),
        );
    }
    assert_eq!(
        preferences_model(&fx.session).general.agent_undo,
        AgentUndo::Ready(Some(7))
    );
    ops.undo_last_arrangement(&mut fx.session);
    assert_eq!(
        preferences_model(&fx.session).general.agent_undo,
        AgentUndo::Undone(Some(7))
    );
    assert_eq!(undo(&mut fx, &mut ops), Outcome::NoChange);
    assert_eq!(
        preferences_model(&fx.session).general.agent_undo,
        AgentUndo::Undone(Some(7))
    );
}

#[test]
fn the_undo_restores_the_monitor_the_agent_changed() {
    let (mut fx, mut ops) = pointer_on_b();
    let (a, b) = (entry(&fx, 0, "A"), entry(&fx, 0, "B"));

    submit(&mut fx, &mut ops, mutate(Command::SetMainPaneRatio(0.7)));
    assert_eq!(entry(&fx, 0, "B").options.main_pane_ratio, 0.7);

    point_at(&mut fx, "A");
    assert_eq!(undo(&mut fx, &mut ops), RESTORED);
    assert_eq!(
        preferences_model(&fx.session).general.agent_undo,
        tessera_core::mcp::activity::AgentUndo::Undone(None)
    );
    assert_eq!((entry(&fx, 0, "A"), entry(&fx, 0, "B")), (a, b));
}

#[test]
fn the_undo_restores_the_workspace_the_agent_changed() {
    let (mut fx, mut ops) = pointer_on_b();
    let first = (entry(&fx, 0, "A"), entry(&fx, 0, "B"));

    submit(
        &mut fx,
        &mut ops,
        mutate(Command::SelectLayout(LayoutId::Grid)),
    );
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    assert_eq!(fx.session.state().workspace, WorkspaceId::new(1));
    fx.handle(Input::Command(Command::SelectLayout(LayoutId::Tall)))
        .expect("the user picks a layout");
    let second = (entry(&fx, 1, "A"), entry(&fx, 1, "B"));

    assert_eq!(undo(&mut fx, &mut ops), RESTORED);
    assert_eq!((entry(&fx, 0, "A"), entry(&fx, 0, "B")), first);
    assert_eq!((entry(&fx, 1, "A"), entry(&fx, 1, "B")), second);
}

#[test]
fn the_undo_keeps_what_the_user_changed_and_a_restart_keeps_the_undo() {
    let (mut fx, mut ops) = pointer_on_b();
    let b = entry(&fx, 0, "B");

    submit(
        &mut fx,
        &mut ops,
        mutate(Command::SelectLayout(LayoutId::Grid)),
    );
    point_at(&mut fx, "A");
    for command in [
        Command::SelectLayout(LayoutId::Tall),
        Command::DisableTiling,
    ] {
        fx.handle(Input::Command(command)).expect("the user acts");
    }
    assert_eq!(undo(&mut fx, &mut ops), RESTORED);
    assert_eq!(entry(&fx, 0, "A").layout(), LayoutId::Tall);
    assert_eq!(entry(&fx, 0, "B"), b);
    assert!(!fx.session.state().policy.tiling_enabled);

    fx.write_scheduled_save();
    let restarted = reopen(&fx.config, &fx.shared);
    let kept = restarted.state().layouts()[&restarted
        .state()
        .layout_slot(Some(output_id(&restarted, "B")))]
        .clone();
    assert_eq!((kept.layout(), kept.options), (b.layout(), b.options));
}

#[test]
fn the_undo_turns_tiling_on_again() {
    let (mut fx, mut ops) = pointer_on_b();
    submit(&mut fx, &mut ops, mutate(Command::DisableTiling));
    assert!(!fx.session.state().policy.tiling_enabled);
    assert_eq!(undo(&mut fx, &mut ops), RESTORED);
    assert!(fx.session.state().policy.tiling_enabled);
}

#[test]
fn the_undo_restores_the_custom_layout_of_the_monitor() {
    let (mut fx, mut ops) = pointer_on_b();
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral", "x",
        )])));
    let spiral = LayoutChoice::Custom("spiral".to_owned());

    submit(
        &mut fx,
        &mut ops,
        Request::Agent(AgentRequest::SelectCustomLayout("spiral".to_owned())),
    );
    assert_eq!(entry(&fx, 0, "B").choice(), spiral);
    submit(
        &mut fx,
        &mut ops,
        mutate(Command::SelectLayout(LayoutId::Grid)),
    );
    assert_eq!(entry(&fx, 0, "B").choice(), LayoutChoice::Native);

    point_at(&mut fx, "A");
    let mut answer = submit(
        &mut fx,
        &mut ops,
        Request::Agent(AgentRequest::RestoreLastArrangement),
    );
    assert_eq!(entry(&fx, 0, "A").choice(), LayoutChoice::Native);
    assert_eq!(entry(&fx, 0, "B").choice(), spiral);
    // The double never finishes an evaluation, and the undo waits for the script it restored.
    fx.handle(Input::Tick).expect("the tick observes");
    ops.evaluate(&fx.session, Instant::now());
    assert!(answer.try_recv().is_err());
}

/// A step the undo cannot restore leaves the last layout change of the agent to be undone.
#[test]
fn a_later_step_without_a_layout_change_keeps_the_undo() {
    let (mut fx, mut ops) = pointer_on_b();
    let b = entry(&fx, 0, "B");
    for command in [
        Command::SelectLayout(LayoutId::Grid),
        Command::ToggleFloat,
        Command::FocusMain,
    ] {
        submit(&mut fx, &mut ops, mutate(command));
    }
    assert!(matches!(
        preferences_model(&fx.session).general.agent_undo,
        tessera_core::mcp::activity::AgentUndo::Ready(_)
    ));
    // The fake leaves its windows where they are, so no observation confirms this undo.
    submit(
        &mut fx,
        &mut ops,
        Request::Agent(AgentRequest::RestoreLastArrangement),
    );
    assert_eq!(entry(&fx, 0, "B"), b);
}

#[test]
fn an_undo_that_restores_nothing_says_so() {
    let (mut fx, mut ops) = pointer_on_b();
    submit(&mut fx, &mut ops, mutate(Command::ToggleFloat));
    assert!(!matches!(
        preferences_model(&fx.session).general.agent_undo,
        tessera_core::mcp::activity::AgentUndo::Ready(_)
    ));
    assert_eq!(undo(&mut fx, &mut ops), Outcome::NoChange);

    // The user put the layout back by hand before the undo.
    submit(&mut fx, &mut ops, mutate(Command::SetMainPaneRatio(0.7)));
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.4)))
        .expect("the user puts the ratio back");
    assert_eq!(undo(&mut fx, &mut ops), Outcome::NoChange);
}

#[test]
fn the_undo_after_two_layout_changes_restores_the_state_before_the_second() {
    let (mut fx, mut ops) = pointer_on_b();
    for layout in [LayoutId::Grid, LayoutId::Tall] {
        submit(&mut fx, &mut ops, mutate(Command::SelectLayout(layout)));
    }
    assert_eq!(undo(&mut fx, &mut ops), RESTORED);
    assert_eq!(entry(&fx, 0, "B").layout(), LayoutId::Grid);
}

#[test]
fn review_the_undo_after_the_user_shared_the_layout_restores_tiling() {
    let (mut fx, mut ops) = pointer_on_b();
    submit(
        &mut fx,
        &mut ops,
        Request::Agent(AgentRequest::MutateBatch(vec![
            ("agent", Command::SetMainPaneRatio(0.7)),
            ("agent", Command::DisableTiling),
        ])),
    );
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::Shared,
    )))
    .expect("the user shares one layout");
    let outcome = undo(&mut fx, &mut ops);
    assert_eq!(
        (outcome, fx.session.state().policy.tiling_enabled),
        (RESTORED, true)
    );
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .expect("each monitor has its own layout again");
    assert_eq!(entry(&fx, 0, "B").options.main_pane_ratio, 0.4);
}

/// What selecting the custom layout `spiral` answers at once; `None` while it waits.
fn select_spiral(fx: &mut Fixture, ops: &mut PendingOps) -> Option<Outcome> {
    let request = Request::Agent(AgentRequest::SelectCustomLayout("spiral".to_owned()));
    match submit(fx, ops, request).try_recv() {
        Ok(Response::Mutation(outcome, _)) => Some(outcome),
        Ok(other) => panic!("a selection answers with an outcome: {other:?}"),
        Err(_) => None,
    }
}

/// Only the custom layout that arranges the monitor is already there: a stored one that is not
/// loaded is loaded, or refused when its script cannot be read.
#[test]
fn selecting_a_stored_custom_layout_that_is_not_in_force_is_no_repeat() {
    let readable = || Box::new(FakeCustomLayouts::with_scripts(&[("spiral", "x")]));
    let (mut fx, mut ops) = pointer_on_b();
    fx.session.install_custom_layouts(readable());
    assert_eq!(select_spiral(&mut fx, &mut ops), None);
    assert_eq!(select_spiral(&mut fx, &mut ops), Some(Outcome::NoChange));

    fx.session.install_custom_layouts(Box::new(
        FakeCustomLayouts::default().with_unreadable("spiral"),
    ));
    let refused = select_spiral(&mut fx, &mut ops);
    assert!(
        matches!(
            refused,
            Some(Outcome::Rejected {
                code: RejectCode::Layout,
                ..
            })
        ),
        "{refused:?}"
    );

    fx.session.install_custom_layouts(readable());
    assert_eq!(select_spiral(&mut fx, &mut ops), None);
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_some()
    );
}

/// The backend is down while a window of the other monitor is off its place, so arranging fails:
/// the selection stays and waits, and the configuration holds what the session holds.
#[test]
fn a_custom_layout_the_backend_cannot_arrange_yet_is_not_refused() {
    let (mut fx, mut ops) = pointer_on_b();
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral", "x",
        )])));
    let clock = fx.manual_clock();
    for window in &mut fx
        .shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
    {
        window.frame = rect(60, 60, 300, 300);
    }
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;
    assert!(fx.handle(Input::Tick).is_err(), "the backend is down");
    // The wait of the request that failed is over, so the selection sends it again.
    clock.advance(std::time::Duration::from_secs(30));
    fx.shared.take();
    let outcome = select_spiral(&mut fx, &mut ops);
    assert!(!fx.shared.take().is_empty(), "the selection arranged");
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = false;
    clock.advance(tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY);
    fx.handle(Input::Tick).expect("the tick saves");

    let selected = entry(&fx, 0, "B").choice() != LayoutChoice::Native;
    let stored = std::fs::read_to_string(&fx.config)
        .unwrap()
        .contains("spiral");
    assert_eq!((outcome, selected, stored), (None, true, true));
}

/// A script that cannot be read and a session without the license refuse before anything changes.
#[rstest::rstest]
#[case::unreadable_script(true)]
#[case::no_license(false)]
fn a_refused_custom_layout_changes_neither_the_session_nor_the_configuration(
    #[case] licensed: bool,
) {
    let (mut fx, mut ops) = pointer_on_b();
    let layouts = if licensed {
        FakeCustomLayouts::default().with_unreadable("spiral")
    } else {
        fx.session.with_feature_access(free());
        FakeCustomLayouts::with_scripts(&[("spiral", "x")])
    };
    fx.session.install_custom_layouts(Box::new(layouts));
    let before = fx.session.state().clone();

    let refused = select_spiral(&mut fx, &mut ops);
    assert!(
        matches!(refused, Some(Outcome::Rejected { .. })),
        "{refused:?}"
    );
    assert!(&before == fx.session.state());
    fx.write_scheduled_save();
    let stored = std::fs::read_to_string(&fx.config).unwrap();
    assert!(!stored.contains("spiral"), "{stored}");
}

const TWO_LAYOUTS: ArrangementMode = ArrangementMode::IndependentPerOutput;
const ONE_LAYOUT: ArrangementMode = ArrangementMode::Shared;

/// The layout, the ratio and the count that arrange B.
fn on_b(fx: &Fixture) -> (LayoutId, f64, usize) {
    let shown = fx
        .session
        .state()
        .effective(Some(output_id(&fx.session, "B")));
    let options = shown.options;
    (
        shown.layout(),
        options.main_pane_ratio,
        options.main_pane_count,
    )
}

/// The user acts where the agent did: the undo takes back the value of the agent, keeps the step
/// of the user and says so.
#[rstest::rstest]
fn the_undo_keeps_a_later_step_of_the_user(
    #[values(TWO_LAYOUTS, ONE_LAYOUT)] arrangement: ArrangementMode,
    #[values(true, false)] layout: bool,
) {
    let (mut fx, mut ops) = pointer_on_b();
    fx.handle(Input::Command(Command::SelectArrangement(arrangement)))
        .expect("the arrangement applies");
    let before = on_b(&fx);
    let (agent, user) = if layout {
        (
            Command::SetMainPaneCount(3),
            Command::SelectLayout(LayoutId::Grid),
        )
    } else {
        (Command::SetMainPaneRatio(0.7), Command::SetMainPaneCount(2))
    };
    submit(&mut fx, &mut ops, mutate(agent));
    fx.handle(Input::Command(user)).expect("the user acts");
    let expected = if layout {
        (LayoutId::Grid, 0.5, before.2)
    } else {
        (before.0, before.1, 2)
    };

    assert!(undo_answer(&mut fx, &mut ops).1, "the answer says it");
    assert_eq!(on_b(&fx), expected);
}

/// The layout the user picked has its own ratio, so nothing of the agent is left to undo.
#[rstest::rstest]
fn the_undo_leaves_a_layout_the_user_picked_alone(
    #[values(TWO_LAYOUTS, ONE_LAYOUT)] arrangement: ArrangementMode,
    #[values(Command::SelectLayout(LayoutId::Grid), Command::SetMainPaneRatio(0.7))] agent: Command,
) {
    let (mut fx, mut ops) = pointer_on_b();
    fx.handle(Input::Command(Command::SelectArrangement(arrangement)))
        .expect("the arrangement applies");
    submit(&mut fx, &mut ops, mutate(agent));
    fx.handle(Input::Command(Command::SelectLayout(LayoutId::Column)))
        .expect("the user picks a layout");
    let picked = on_b(&fx);
    assert_eq!(undo_answer(&mut fx, &mut ops), (Outcome::NoChange, true));
    assert_eq!(on_b(&fx), picked);
}

/// A step of the user that sets the value of the agent again leaves no trace, so the undo takes
/// the value back.
#[rstest::rstest]
fn the_undo_takes_back_a_value_the_user_picked_too(
    #[values(TWO_LAYOUTS, ONE_LAYOUT)] arrangement: ArrangementMode,
) {
    let (mut fx, mut ops) = pointer_on_b();
    fx.handle(Input::Command(Command::SelectArrangement(arrangement)))
        .expect("the arrangement applies");
    let before = on_b(&fx);
    submit(&mut fx, &mut ops, mutate(Command::SetMainPaneRatio(0.7)));
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.7)))
        .expect("the user sets the same ratio");
    assert_eq!(undo(&mut fx, &mut ops), RESTORED);
    assert_eq!(on_b(&fx), before);
}

/// The user shares one layout after the agent changed a monitor: the entry of the monitor, which
/// the shared layout hides, follows the same rule.
#[test]
fn the_undo_keeps_a_later_step_on_a_monitor_that_one_shared_layout_hides() {
    let (mut fx, mut ops) = pointer_on_b();
    submit(&mut fx, &mut ops, mutate(Command::SetMainPaneRatio(0.7)));
    for command in [
        Command::SetMainPaneCount(2),
        Command::SelectArrangement(ONE_LAYOUT),
    ] {
        fx.handle(Input::Command(command)).expect("the user acts");
    }
    assert!(undo_answer(&mut fx, &mut ops).1, "the answer says it");
    fx.handle(Input::Command(Command::SelectArrangement(TWO_LAYOUTS)))
        .expect("each monitor has its own layout again");
    let options = entry(&fx, 0, "B").options;
    assert_eq!((options.main_pane_ratio, options.main_pane_count), (0.4, 2));
}

#[test]
fn the_undo_of_a_custom_layout_keeps_the_count_the_user_set() {
    let (mut fx, mut ops) = pointer_on_b();
    fx.session
        .install_custom_layouts(Box::new(FakeCustomLayouts::with_scripts(&[(
            "spiral", "x",
        )])));
    let before = entry(&fx, 0, "B");
    assert_eq!(select_spiral(&mut fx, &mut ops), None);
    fx.handle(Input::Command(Command::SetMainPaneCount(3)))
        .expect("the user sets the count");

    submit(
        &mut fx,
        &mut ops,
        Request::Agent(AgentRequest::RestoreLastArrangement),
    );
    let after = entry(&fx, 0, "B");
    assert_eq!(
        (after.layout(), after.choice()),
        (before.layout(), before.choice())
    );
    assert_eq!(after.options.main_pane_count, 3);
}

#[test]
fn first_question_undo_of_a_layout_never_votes_on_tiling() {
    use tessera_app::wiring::{App, StartupEnv, SystemClock};
    use tessera_app_test_support::harness::Factory;
    let (mut fx, mut ops) = pointer_on_b();
    let marker = fx.config.with_file_name("welcome-pending");
    std::fs::write(&marker, "").unwrap();
    let factory = Box::leak(Box::new(Factory(fx.shared.clone())));
    fx.session = App::load_with_registry_and_env(
        fx.config.clone(),
        "en",
        &tessera_backend::BackendRegistry::new().register(factory),
        Box::new(SystemClock),
        StartupEnv {
            first_question: true,
            ..StartupEnv::hermetic()
        },
    )
    .unwrap()
    .0;
    fx.session.handle(Input::Start).result.unwrap();
    fx.shared.take();
    let _answer = submit(
        &mut fx,
        &mut ops,
        mutate(Command::SelectLayout(LayoutId::Grid)),
    );
    assert!(fx.session.welcome().is_some());
    let before = std::fs::read(&fx.config).unwrap();
    ops.undo_last_arrangement(&mut fx.session);
    assert_eq!(std::fs::read(&fx.config).unwrap(), before);
    assert_eq!(std::fs::read(&marker).unwrap(), Vec::<u8>::new());
    assert!(fx.session.welcome().is_some());
    assert!(fx.session.config().tiling_enabled);
    assert!(marker.is_file());
    let log = fx.shared.take();
    assert!(
        !log.iter()
            .any(|s| s.starts_with("geometry:") || s.starts_with("minimize:")),
        "{log:?}"
    );
    assert!(!fx.session.state().policy.tiling_enabled);
}

#[test]
fn first_question_undo_skips_a_switch_already_restored() {
    let (fx, _) = pointer_on_b();
    let mut state = fx.session.state().clone();
    state.update_policy(|policy| policy.tiling_enabled = false);
    let snapshot = tessera_control::ArrangementSnapshot {
        tiling_enabled: Some(false),
        ..Default::default()
    };
    assert!(snapshot.commands(&state).is_empty());
    state.update_policy(|policy| policy.tiling_enabled = true);
    assert_eq!(snapshot.commands(&state), vec![Command::DisableTiling]);
}

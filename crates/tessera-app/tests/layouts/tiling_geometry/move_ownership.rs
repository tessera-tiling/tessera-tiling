// SPDX-License-Identifier: GPL-3.0-or-later
//! Refusals belong to the operation whose backend request was refused.

use crate::tiling_geometry::common::*;
use std::time::{Duration, Instant};
use tessera_app::control::{ControlJob, PendingOps};
use tessera_app::wiring::Clock;
use tessera_control::{AgentRequest, Request, Response};
use tessera_core::Command;
use tokio::sync::oneshot;

fn batch(
    fx: &mut Fixture,
    commands: Vec<Command>,
    now: Instant,
) -> (PendingOps, oneshot::Receiver<Response>) {
    let (reply, result) = oneshot::channel();
    let mut pending = PendingOps::default();
    pending.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(AgentRequest::MutateBatch(
                commands
                    .into_iter()
                    .map(|command| ("ownership-test", command))
                    .collect(),
            )),
            deadline: Duration::from_secs(10),
            reply,
        },
        now,
    );
    (pending, result)
}

fn on_output_b(line: &str, window: u64) -> bool {
    line.strip_prefix(&format!("geometry:{window}:"))
        .and_then(|frame| frame.split(',').next())
        .and_then(|x| x.parse::<i32>().ok())
        .is_some_and(|x| x >= 1000)
}

#[test]
fn refusal_of_the_first_same_destination_move_keeps_the_last_request_and_follow() {
    let mut fx = fixture("follow-monitor-thrown-windows: true\n");
    let clock = fx.manual_clock();
    let window = tessera_backend::WindowId::new(2);
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    fx.shared.take();
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(window);
    let (_pending, _reply) = batch(
        &mut fx,
        vec![
            Command::MoveWindowToOutput { window, output: b },
            Command::MoveWindowToOutput { window, output: a },
            Command::MoveWindowToOutput { window, output: b },
        ],
        clock.now(),
    );
    let refused = fx.shared.take();
    assert!(
        refused.iter().any(|line| line == "geometry-denied:2"),
        "{refused:?}"
    );
    assert_eq!(
        fx.session
            .state()
            .window(window)
            .unwrap()
            .intent
            .output
            .as_ref()
            .map(|intent| intent.value),
        Some(b),
        "the first refusal must not withdraw the last accepted request",
    );
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = None;
    let mut log = Vec::new();
    for _ in 0..3 {
        clock.advance(Duration::from_secs(1));
        let _ = fx.handle(Input::Tick);
        log.extend(fx.shared.take());
    }
    let arrived = log
        .iter()
        .position(|line| on_output_b(line, 2))
        .expect("the last request reaches B");
    assert!(
        log.iter().skip(arrived + 1).any(|line| line == "focus:2"),
        "{log:?}"
    );
}

#[test]
fn an_earlier_destination_refusal_does_not_remove_the_next_user_origin() {
    let mut desktop = snapshot();
    let mut c = desktop.outputs[1].clone();
    c.output = tessera_backend::OutputId::new(3);
    c.name = "C".into();
    c.frame = Some(rect(2000, 0, 1000, 800));
    desktop.outputs.push(c);
    desktop.screen = rect(0, 0, 3000, 800);
    let mut fx = fixture_with("follow-monitor-thrown-windows: true\n", Some(desktop));
    let clock = fx.manual_clock();
    let window = tessera_backend::WindowId::new(2);
    let b = output_id(&fx.session, "B");
    let c = output_id(&fx.session, "C");
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(window);
    fx.shared.take();
    let (_pending, _reply) = batch(
        &mut fx,
        vec![
            Command::MoveWindowToOutput { window, output: b },
            Command::MoveWindowToOutput { window, output: c },
        ],
        clock.now(),
    );
    assert_eq!(
        fx.session
            .state()
            .window(window)
            .unwrap()
            .intent
            .output
            .as_ref()
            .map(|intent| intent.value),
        Some(c)
    );
    let mut log = fx.shared.take();
    for _ in 0..3 {
        clock.advance(Duration::from_secs(1));
        let _ = fx.handle(Input::Tick);
        log.extend(fx.shared.take());
    }
    assert!(
        !log.iter().any(|line| line == "focus:2"),
        "both requests were refused: {log:?}"
    );
}

#[rstest::rstest]
#[case::follow(true, false)]
#[case::delayed_return(false, false)]
#[case::follow_with_independent_focus(true, true)]
#[case::delayed_return_with_independent_focus(false, true)]
fn both_workspace_moves_in_one_batch_are_refused_without_follow_or_retry(
    #[case] follow: bool,
    #[case] independent_focus: bool,
) {
    use tessera_app_test_support::assert_eq;
    use tessera_backend::WindowId;
    use tessera_core::WorkspaceId;

    let desktop = snapshot();
    let before = desktop.windows.clone();
    let mut fx = fixture_with(
        &format!("follow-space-thrown-windows: {follow}\n"),
        Some(desktop),
    );
    let clock = fx.manual_clock();
    fx.handle(Input::Tick).unwrap();
    let window = WindowId::new(2);
    let source = WorkspaceId::new(0);
    let first = WorkspaceId::new(1);
    let second = WorkspaceId::new(2);
    let output = output_id(&fx.session, "A");
    assert_eq!(fx.session.state().workspace, source);
    *fx.shared.faults.fail_workspace_move.lock().unwrap() = Some(window);
    fx.shared.take();
    let mut commands = vec![
        Command::MoveWindowToWorkspace {
            window,
            workspace: first,
        },
        Command::MoveWindowToWorkspace {
            window,
            workspace: second,
        },
    ];
    if independent_focus {
        commands.push(Command::FocusWindow(WindowId::new(3)));
    }
    let (_pending, _reply) = batch(&mut fx, commands, clock.now());
    let mut log = fx.shared.take();
    assert_eq!(
        log.iter()
            .filter(|line| line.starts_with("workspace:"))
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["workspace:2:1"],
        "the first backend refusal is processed before the second move: {log:?}"
    );
    assert_eq!(
        fx.session
            .state()
            .window(window)
            .unwrap()
            .intent
            .workspace
            .as_ref()
            .map(|intent| intent.value),
        Some(second),
        "refusing the first operation must leave the second intent pending"
    );
    clock.advance(Duration::from_secs(1));
    assert!(
        fx.handle(Input::Tick).is_err(),
        "the second backend move is refused"
    );
    log.extend(fx.shared.take());
    assert!(
        fx.session
            .state()
            .window(window)
            .unwrap()
            .intent
            .workspace
            .is_none(),
        "the second refusal must retire its own intent"
    );
    for _ in 0..3 {
        clock.advance(Duration::from_secs(1));
        fx.handle(Input::Tick).unwrap();
        log.extend(fx.shared.take());
    }
    if independent_focus {
        assert!(log.iter().any(|line| line == "focus:3"), "{log:?}");
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .active_window = Some(WindowId::new(3));
        clock.advance(Duration::from_secs(1));
        fx.handle(Input::Tick).unwrap();
        log.extend(fx.shared.take());
    }
    assert_eq!(
        log.iter()
            .filter(|line| line.starts_with("workspace:"))
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["workspace:2:1", "workspace:2:2"],
        "both destinations reach the backend once, with no retry: {log:?}"
    );
    assert!(
        !log.iter().any(|line| line.starts_with("activate:")),
        "neither refusal may activate its destination or a delayed return: {log:?}"
    );
    assert_eq!(
        focused(&log),
        if independent_focus { vec![3] } else { vec![] },
        "only the independent focus may reach the backend: {log:?}"
    );
    let state = fx.session.state();
    assert_eq!(state.workspace, source);
    assert_eq!(
        state.active_window(),
        Some(WindowId::new(if independent_focus { 3 } else { 1 }))
    );
    assert_eq!(state.tiled_window_ids(output), [1, 2].map(WindowId::new));
    assert_eq!(
        state.effective_membership(state.window(window).unwrap()),
        tessera_core::observed::WindowMembership::One(source)
    );
    assert_eq!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .windows,
        before,
        "the refused batch must leave the observed window placements unchanged"
    );
}

#[rstest::rstest]
#[case::refused_first_in_ledger(2, 1)]
#[case::refused_second_in_ledger(1, 2)]
fn refusal_during_another_monitor_move_cancels_only_its_real_owner(
    #[case] arriving: u64,
    #[case] refused: u64,
    #[values(false, true)] independent_focus: bool,
) {
    let mut fx = fixture("follow-monitor-thrown-windows: true\n");
    let clock = fx.manual_clock();
    let output = output_id(&fx.session, "B");
    let denied = tessera_backend::WindowId::new(refused);
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(denied);
    // This ordinary tiling request is due when the first move reconciles.
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.7)))
        .unwrap();
    clock.advance(Duration::from_secs(1));
    fx.shared.take();
    let mut commands = vec![
        Command::MoveWindowToOutput {
            window: tessera_backend::WindowId::new(arriving),
            output,
        },
        Command::MoveWindowToOutput {
            window: denied,
            output,
        },
    ];
    if independent_focus {
        commands.push(Command::FocusWindow(tessera_backend::WindowId::new(3)));
    }
    let (_pending, _reply) = batch(&mut fx, commands, clock.now());
    let mut log = fx.shared.take();
    for _ in 0..3 {
        clock.advance(Duration::from_secs(1));
        let _ = fx.handle(Input::Tick);
        log.extend(fx.shared.take());
    }
    assert!(
        log.iter()
            .any(|line| line == &format!("geometry-denied:{refused}")),
        "{log:?}"
    );
    assert!(
        !log.iter().any(|line| line == &format!("focus:{refused}")),
        "{log:?}"
    );
    assert!(
        log.iter().any(|line| line == &format!("focus:{arriving}")),
        "{log:?}"
    );
    assert!(
        log.iter().any(|line| on_output_b(line, arriving)),
        "{log:?}"
    );
    if independent_focus {
        assert_eq!(
            log.iter()
                .rfind(|line| line.starts_with("focus:"))
                .map(String::as_str),
            Some("focus:3")
        );
    }
}

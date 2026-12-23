// SPDX-License-Identifier: Elastic-2.0
use super::*;
use tessera_backend::BackendOperation;

#[test]
fn a_mutation_without_its_tool_is_refused_by_policy_and_never_applied() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let mut reply = submit_as(
        &mut fx,
        &mut ops,
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: mutating_tool().name,
            command: Command::SetWindowSticky {
                window: W1,
                sticky: true,
            },
        }),
        None,
        Instant::now(),
    );
    assert_eq!(
        outcome(reply.try_recv().expect("answered at once")),
        Outcome::Rejected {
            code: RejectCode::PolicyDenied,
            detail: None
        }
    );
    assert_eq!(ops.next_deadline(), None, "nothing waits for a backend");
}

#[test]
fn missing_facet_is_unsupported_immediately() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    *fx.shared.faults.hide_sticky.lock().unwrap() = true;
    let mut ops = PendingOps::default();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::SetWindowSticky {
            window: W1,
            sticky: true,
        },
        Instant::now(),
    );
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Unsupported {
            facet: BackendOperation::WindowSticky.as_str().into()
        }
    );
}

/// The throw to another space ends with an activation of that space: a backend
/// without it answers `unsupported`, not a `backend_failed` that invites a retry.
#[test]
fn a_workspace_move_without_workspace_activation_is_unsupported_not_backend_failed() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    *fx.shared.faults.hide_workspace_activation.lock().unwrap() = true;
    let mut ops = PendingOps::default();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::MoveWindowToWorkspace {
            window: W1,
            workspace: WorkspaceId::new(2),
        },
        Instant::now(),
    );
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Unsupported {
            facet: BackendOperation::WorkspaceActivate.as_str().into()
        }
    );
}

/// Turning tiling on where windows cannot be placed (macOS without
/// Accessibility) answers `unsupported` naming the missing operation, from the
/// dry run, never a `backend_failed`; turning it off stays accepted.
#[test]
fn turning_tiling_on_without_window_placement_is_unsupported_not_backend_failed() {
    // The registry takes a `'static` factory; this test is its only user.
    static FACTORY: std::sync::LazyLock<NoPlacement> =
        std::sync::LazyLock::new(|| NoPlacement(Factory(std::sync::Arc::new(Shared::default()))));
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        "tiling-enabled: false\nlayouts:\n  - tall\n",
        Some(snapshot()),
        std::sync::Arc::clone(&FACTORY.0.0),
        &*FACTORY,
        "en",
    );
    let mut ops = PendingOps::default();
    for command in [Command::EnableTiling, Command::ToggleTiling] {
        let mut reply = mutate(&mut fx, &mut ops, command.clone(), Instant::now());
        assert_eq!(
            outcome(reply.try_recv().unwrap()),
            unsupported(BackendOperation::WindowMove),
            "{command:?}"
        );
    }
    assert!(!fx.session.state().policy.tiling_enabled);
    let mut reply = mutate(&mut fx, &mut ops, Command::DisableTiling, Instant::now());
    // Past the pre-check: no `unsupported` answer, the op waits for confirmation.
    assert_eq!(
        reply.try_recv().unwrap_err(),
        tokio::sync::oneshot::error::TryRecvError::Empty
    );
}

fn unsupported(facet: BackendOperation) -> Outcome {
    Outcome::Unsupported {
        facet: facet.as_str().into(),
    }
}

/// Windows 4 and 5 open next to windows 1 to 3 on output A under
/// `window-max-count: 3`: the next re-tile minimizes windows 2 and 3.
fn over_the_window_limit() -> Fixture {
    let mut inventory = snapshot();
    inventory.windows = (1..=3)
        .map(|id| window(id, SCREEN_A, rect(0, 0, 500, 800)))
        .collect();
    let mut fx = fixture_with(
        "layouts:\n  - tall\nwindow-max-count: 3\n",
        Some(inventory.clone()),
    );
    for id in [4, 5] {
        inventory
            .windows
            .push(window(id, SCREEN_A, rect(0, 0, 500, 800)));
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowAppeared(WindowId::new(id)));
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.tick();
    fx.shared.take();
    fx
}

fn retile_over_the_limit(fx: &mut Fixture) -> Receiver<Response> {
    mutate(
        fx,
        &mut PendingOps::default(),
        Command::SelectLayout(tessera_core::layout::LayoutId::Tall),
        Instant::now(),
    )
}

#[test]
fn a_window_limit_minimize_without_the_minimize_facet_is_unsupported() {
    let mut fx = over_the_window_limit();
    *fx.shared.faults.hide_minimize.lock().unwrap() = true;
    let mut reply = retile_over_the_limit(&mut fx);
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        unsupported(BackendOperation::WindowMinimize)
    );
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("minimize:"))
    );
}

#[test]
fn a_window_limit_minimize_with_the_minimize_facet_is_applied() {
    let mut fx = over_the_window_limit();
    let _reply = retile_over_the_limit(&mut fx);
    let log = fx.shared.take();
    assert!(log.iter().any(|line| line == "minimize:2"), "{log:?}");
}

/// A floating window on output A, the backend settled on it.
fn floating_w1() -> Fixture {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    for _ in 0..3 {
        fx.tick();
    }
    fx.shared.take();
    fx
}

#[test]
fn an_output_move_without_a_geometry_facet_is_unsupported() {
    let mut fx = floating_w1();
    *fx.shared.faults.hide_geometry_request.lock().unwrap() = true;
    *fx.shared.faults.hide_geometry_submit.lock().unwrap() = true;
    let mut reply = mutate(
        &mut fx,
        &mut PendingOps::default(),
        Command::MoveWindowToOutput {
            window: W1,
            output: OUTPUT_B,
        },
        Instant::now(),
    );
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        unsupported(BackendOperation::WindowMove)
    );
    assert!(fx.shared.take().is_empty());
}

#[test]
fn an_output_move_with_a_geometry_facet_reaches_the_backend() {
    let mut fx = floating_w1();
    let mut ops = PendingOps::default();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::MoveWindowToOutput {
            window: W1,
            output: OUTPUT_B,
        },
        Instant::now(),
    );
    // Pending the backend's observation: not refused, and the sender is alive.
    assert_eq!(
        reply.try_recv().unwrap_err(),
        tokio::sync::oneshot::error::TryRecvError::Empty
    );
    assert!(!fx.shared.take().is_empty());
}

/// An async-only or request-only backend still offers `WindowMove`: the move
/// is pending the backend's observation, not refused.
fn output_move_with_one_geometry_facet_hidden(hide_request: bool) {
    let mut fx = floating_w1();
    *fx.shared.faults.hide_geometry_request.lock().unwrap() = hide_request;
    *fx.shared.faults.hide_geometry_submit.lock().unwrap() = !hide_request;
    let mut ops = PendingOps::default();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::MoveWindowToOutput {
            window: W1,
            output: OUTPUT_B,
        },
        Instant::now(),
    );
    assert_eq!(
        reply.try_recv().unwrap_err(),
        tokio::sync::oneshot::error::TryRecvError::Empty
    );
}

#[test]
fn an_output_move_with_only_the_geometry_request_hidden_is_pending() {
    output_move_with_one_geometry_facet_hidden(true);
}

#[test]
fn an_output_move_with_only_the_geometry_submit_hidden_is_pending() {
    output_move_with_one_geometry_facet_hidden(false);
}

/// Output B holds no window, so the screen focus is a `FocusOutput`.
fn empty_output_b() -> Fixture {
    let mut inventory = snapshot();
    inventory.windows[2] = window(3, SCREEN_A, rect(1000, 0, 500, 800));
    fixture_with(CONFIG, Some(inventory))
}

fn focus_output_b(fx: &mut Fixture, ops: &mut PendingOps) -> Receiver<Response> {
    mutate(
        fx,
        ops,
        Command::FocusScreen(tessera_core::commands::ScreenTarget::Index(1)),
        Instant::now(),
    )
}

#[test]
fn focusing_an_empty_output_without_the_focus_facet_is_unsupported() {
    let mut fx = empty_output_b();
    *fx.shared.faults.hide_focus_request.lock().unwrap() = true;
    let mut reply = focus_output_b(&mut fx, &mut PendingOps::default());
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        unsupported(BackendOperation::WindowFocusRequest)
    );
}

#[test]
fn focusing_an_empty_output_with_the_focus_facet_passes_the_pre_check() {
    let mut fx = empty_output_b();
    let mut ops = PendingOps::default();
    let mut reply = focus_output_b(&mut fx, &mut ops);
    // Past the pre-check: no `unsupported` answer, the op waits for the backend.
    assert_eq!(
        reply.try_recv().unwrap_err(),
        tokio::sync::oneshot::error::TryRecvError::Empty
    );
}

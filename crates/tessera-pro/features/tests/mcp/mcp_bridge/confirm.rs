// SPDX-License-Identifier: Elastic-2.0
use super::*;

fn sticky_inventory() -> tessera_backend::Snapshot {
    let mut inventory = snapshot();
    inventory.windows[0].state.sticky = tessera_core::observed::Observed::Known(true);
    inventory.windows[0].membership = tessera_core::observed::WindowMembership::All;
    inventory
}

#[test]
fn sticky_request_is_confirmed_only_after_the_backend_snapshot_shows_it() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::SetWindowSticky {
            window: W1,
            sticky: true,
        },
        t0,
    );

    // The reducer already set the flag, but the backend has not shown it.
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert!(
        reply.try_recv().is_err(),
        "no answer before the backend shows the flag"
    );

    *fx.shared.inventory.lock().unwrap() = Some(sticky_inventory());
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(200));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

#[test]
fn sticky_request_times_out_as_unconfirmed_with_the_last_observed_state() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::SetWindowSticky {
            window: W1,
            sticky: true,
        },
        t0,
    );
    assert_eq!(ops.next_deadline(), Some(t0 + CONFIRM_DEADLINE));

    tick(
        &mut fx,
        &mut ops,
        t0 + CONFIRM_DEADLINE + Duration::from_millis(1),
    );
    match reply.try_recv().unwrap() {
        Response::Mutation(outcome, state) => {
            assert_eq!(
                outcome,
                Outcome::Unconfirmed {
                    reason: UnconfirmedReason::Timeout,
                    windows: vec![],
                    detail: None
                }
            );
            assert_eq!(state.window_count, 3);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(ops.next_deadline(), None);
}

#[test]
fn core_error_is_rejected_with_a_stable_code() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::FocusWindow(WindowId::new(99)),
        Instant::now(),
    );
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Rejected {
            code: RejectCode::UnknownWindow,
            detail: None
        }
    );
}

#[test]
fn noop_is_no_change_not_confirmed() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::SetWindowFloating {
            window: W1,
            floating: false,
        },
        Instant::now(),
    );
    assert_eq!(outcome(reply.try_recv().unwrap()), Outcome::NoChange);
}

#[test]
fn workspace_move_is_confirmed_only_when_the_backend_shows_the_window_there() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    let command = Command::MoveWindowToWorkspace {
        window: W1,
        workspace: WorkspaceId::new(2),
    };
    let mut reply = mutate(&mut fx, &mut ops, command, t0);

    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert!(
        reply.try_recv().is_err(),
        "the backend still shows workspace 0"
    );

    let mut inventory = w1_on_workspace_two();
    // The throw follows the window (the default), so the user ends up there.
    inventory.workspace = tessera_core::WorkspaceId::new(2);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(200));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

#[test]
fn focus_request_is_confirmed_from_the_observed_active_window() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::FocusWindow(WindowId::new(2)),
        t0,
    );

    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert!(
        reply.try_recv().is_err(),
        "the backend still reports window 1 focused"
    );

    let mut inventory = snapshot();
    inventory.active_window = Some(WindowId::new(2));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(200));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

#[test]
fn policy_confirmation_requires_no_standing_divergence() {
    let mut fx = fixture_off_plan(CONFIG);
    // The windows leave their tiles again, so the divergence stands.
    fx.every_window_goes_back();
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    fx.tick();
    assert!(
        !fx.session.divergences().is_empty(),
        "the off-plan windows diverge from the plan"
    );

    let mut reply = mutate(&mut fx, &mut ops, Command::SetMainPaneRatio(0.6), t0);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert!(
        reply.try_recv().is_err(),
        "a standing divergence blocks the confirmation"
    );

    tick(
        &mut fx,
        &mut ops,
        t0 + CONFIRM_DEADLINE + Duration::from_millis(1),
    );
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Unconfirmed {
            reason: UnconfirmedReason::Divergence,
            windows: (1..=3).map(WindowId::new).collect(),
            detail: None
        }
    );
}

#[test]
fn policy_change_without_divergence_is_confirmed_by_policy() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    for _ in 0..3 {
        fx.tick();
    }
    assert!(
        fx.session.divergences().is_empty(),
        "{:?}",
        fx.session.divergences()
    );

    let mut reply = mutate(&mut fx, &mut ops, Command::SetMainPaneRatio(0.6), t0);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

/// The reducer commits the command before the backend fails the flush that
/// carries it out, and what the flush left undone stays queued for the next
/// tick. `rejected` would invite a resend, and a relative command would then
/// apply twice: the op keeps waiting for its observation.
#[test]
fn a_flush_that_fails_after_the_command_applied_is_not_rejected() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    for _ in 0..3 {
        fx.tick();
    }
    let before = fx.session.state().effective(None).options.main_pane_count;

    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;
    let mut reply = mutate(&mut fx, &mut ops, Command::IncreaseMainPaneCount, t0);

    assert_eq!(
        fx.session.state().effective(None).options.main_pane_count,
        before + 1,
        "the command is applied"
    );
    let answered = reply.try_recv();
    assert!(
        answered.is_err(),
        "an applied command is not answered `rejected`: {answered:?}"
    );
    assert_eq!(ops.next_deadline(), Some(t0 + CONFIRM_DEADLINE));

    // The backend is back: the next observations settle the op, and nothing
    // applied the step a second time.
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = false;
    for step in 1..=3 {
        tick(&mut fx, &mut ops, t0 + Duration::from_millis(100 * step));
    }
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
    assert_eq!(
        fx.session.state().effective(None).options.main_pane_count,
        before + 1
    );
}

/// The agent's floating request is the user's choice, not a rule's: the
/// snapshot that confirms it must not rebuild the flag from the rules.
#[test]
fn floating_request_survives_the_snapshot_that_confirms_it() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    for _ in 0..3 {
        fx.tick();
    }
    assert!(
        fx.session.divergences().is_empty(),
        "{:?}",
        fx.session.divergences()
    );

    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::SetWindowFloating {
            window: W1,
            floating: true,
        },
        t0,
    );
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));

    assert!(
        fx.session.state().window(W1).unwrap().is_floating(),
        "the observation undid a change the agent is told succeeded"
    );
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

/// A stale window id is `rejected: unknown_window`, tiling on or off, as for
/// every other window-id tool; it is never a swap reported as done.
#[test]
fn swapping_an_unknown_window_is_rejected_whatever_the_tiling_state() {
    for tiling in [true, false] {
        let mut fx = fixture_with(CONFIG, Some(snapshot()));
        let mut ops = PendingOps::default();
        if !tiling {
            fx.handle(tessera_app::wiring::Input::Command(Command::DisableTiling))
                .map(drop)
                .unwrap();
        }
        let mut reply = mutate(
            &mut fx,
            &mut ops,
            Command::SwapWindows {
                left: W1,
                right: WindowId::new(99),
            },
            Instant::now(),
        );
        let answer = reply
            .try_recv()
            .expect("rejected at once, not left pending");
        assert_eq!(
            outcome(answer),
            Outcome::Rejected {
                code: RejectCode::UnknownWindow,
                detail: None
            },
            "tiling on: {tiling}"
        );
    }
}

/// The fake window manager shows `W1` on the second output from now on.
fn backend_shows_w1_on_the_second_output(fx: &Fixture) {
    let mut inventory = fx
        .shared
        .inventory
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(snapshot);
    inventory.windows[0].output = Some(SCREEN_B);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
}

#[test]
fn output_move_of_a_floating_window_is_confirmed_only_when_the_backend_shows_it() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    // Floating, the window has no tile: only the transfer effect moves it.
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .map(drop)
        .unwrap();
    for _ in 0..3 {
        fx.tick();
    }
    assert!(
        fx.session.divergences().is_empty(),
        "{:?}",
        fx.session.divergences()
    );
    // The desktop holds the transfer back until the test shows it.
    *fx.shared.windows_go_back.lock().unwrap() = true;

    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::MoveWindowToOutput {
            window: W1,
            output: OUTPUT_B,
        },
        t0,
    );
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert!(
        reply.try_recv().is_err(),
        "the backend still shows window 1 on the first output"
    );

    backend_shows_w1_on_the_second_output(&fx);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(200));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

#[test]
fn output_move_with_tiling_off_is_not_reported_as_no_change() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    // The desktop holds the move back until the test shows it.
    fx.every_window_goes_back();
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    fx.handle(tessera_app::wiring::Input::Command(Command::DisableTiling))
        .map(drop)
        .unwrap();
    fx.tick();

    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::MoveWindowToOutput {
            window: W1,
            output: OUTPUT_B,
        },
        t0,
    );
    assert!(
        reply.try_recv().is_err(),
        "tiling off leaves no frame effect, yet the window is on another output"
    );
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(50));
    assert!(
        reply.try_recv().is_err(),
        "the backend still shows window 1 on the first output"
    );

    backend_shows_w1_on_the_second_output(&fx);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

#[test]
fn output_move_that_the_backend_never_shows_times_out_as_unconfirmed() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    // The window returns to its first monitor after the request.
    fx.every_window_goes_back();
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    fx.handle(tessera_app::wiring::Input::Command(Command::DisableTiling))
        .map(drop)
        .unwrap();
    fx.tick();

    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::MoveWindowToOutput {
            window: W1,
            output: OUTPUT_B,
        },
        t0,
    );
    tick(
        &mut fx,
        &mut ops,
        t0 + CONFIRM_DEADLINE + Duration::from_millis(1),
    );
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Unconfirmed {
            reason: UnconfirmedReason::Timeout,
            windows: vec![],
            detail: None
        }
    );
}

#[test]
fn moving_a_window_to_the_output_it_is_on_is_no_change() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let mut reply = mutate(
        &mut fx,
        &mut ops,
        Command::MoveWindowToOutput {
            window: W1,
            output: OutputId::new(0),
        },
        Instant::now(),
    );
    assert_eq!(outcome(reply.try_recv().unwrap()), Outcome::NoChange);
}

/// With tiling off, a change of the arrangement is kept for when tiling is on again.
#[rstest::rstest]
#[case::layout(Command::SelectLayout(LayoutId::Wide))]
#[case::main_pane_count(Command::SetMainPaneCount(2))]
#[case::main_pane_ratio(Command::SetMainPaneRatio(0.7))]
#[case::wider_main_pane(Command::ExpandMain)]
#[case::narrower_main_pane(Command::ShrinkMain)]
#[case::next_layout(Command::CycleLayout { forward: true })]
fn a_change_of_the_arrangement_with_tiling_off_is_kept(#[case] command: Command) {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    fx.handle(tessera_app::wiring::Input::Command(Command::DisableTiling))
        .map(drop)
        .unwrap();
    fx.tick();
    let before = fx.session.state().effective(None);

    let mut reply = mutate(&mut fx, &mut ops, command, Instant::now());

    assert_ne!(
        fx.session.state().effective(None),
        before,
        "{:?}",
        reply.try_recv()
    );
}

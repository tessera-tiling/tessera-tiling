// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::tiling_geometry::common;
use common::*;

use tessera_app::wiring::preferences_model;
use tessera_backend::{BackendEvent, Snapshot, WindowId};
use tessera_core::conciliation::RetryPolicy;

fn arriving_snapshot() -> Snapshot {
    let mut next = snapshot();
    next.windows.push(window(4, SCREEN_A, rect(0, 0, 300, 300)));
    next
}

#[rstest::rstest]
#[case::ordinary(false)]
#[case::maximized(true)]
fn a_new_window_is_observed_on_its_monitor_before_its_named_workspace_move(
    #[case] maximized: bool,
) {
    let workspace = if maximized { "current" } else { "2" };
    let mut fx = fixture(&format!(
        "float-small-windows: false\nworkspace-assignments:\n  - id: Example\n    workspace: {workspace}\n    monitor: {{key: port-b, name: B}}\n"
    ));
    let id = WindowId::new(4);
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(id, example_metadata());
    let mut arriving = arriving_snapshot();
    arriving.windows.last_mut().unwrap().state.maximized =
        tessera_core::observed::Observed::Known(maximized);
    *fx.shared.inventory.lock().unwrap() = Some(arriving);
    fx.shared.take();
    fx.push_event(BackendEvent::WindowAppeared(id));
    fx.handle(Input::Tick).unwrap();
    let sent = fx.shared.take();
    if maximized {
        assert!(
            !sent.iter().any(|line| line.starts_with("geometry:4:")),
            "{sent:?}"
        );
        let summary = preferences_model(&fx.session)
            .debug
            .diagnostic_summary
            .unwrap();
        assert!(
            summary
                .workspace_assignment_diagnostics
                .iter()
                .any(|row| row.message_id == tessera_i18n::ids::UI_DEBUG_RULE_MONITOR_UNAVAILABLE)
        );
        let unmaximized = arriving_snapshot();
        fx.push_event(BackendEvent::WindowStateChanged {
            window: id,
            state: unmaximized.windows.last().unwrap().state,
        });
        *fx.shared.inventory.lock().unwrap() = Some(unmaximized);
        fx.handle(Input::Tick).unwrap();
        let sent = fx.shared.take();
        assert!(
            sent.iter()
                .any(|line| line.starts_with("geometry:4:") && line != "geometry:4:1000,0,300x300"),
            "{sent:?}"
        );
        return;
    }
    assert!(
        sent.iter().any(|line| line == "geometry:4:1000,0,300x300"),
        "{sent:?}"
    );
    assert!(!sent.iter().any(|line| line == "workspace:4:2"), "{sent:?}");
    assert!(
        !sent
            .iter()
            .any(|line| line.starts_with("geometry:1:") || line.starts_with("geometry:2:")),
        "{sent:?}"
    );

    let mut landed = arriving_snapshot();
    *landed.windows.last_mut().unwrap() = window(4, SCREEN_B, rect(1000, 0, 300, 300));
    *fx.shared.inventory.lock().unwrap() = Some(landed);
    fx.handle(Input::Tick).unwrap();
    let sent = fx.shared.take();
    assert!(sent.iter().any(|line| line == "workspace:4:2"), "{sent:?}");
    assert!(
        !sent
            .iter()
            .any(|line| line.starts_with("geometry:1:") || line.starts_with("geometry:2:")),
        "{sent:?}"
    );
}

#[test]
fn a_new_window_that_lands_gets_one_monitor_destination_request() {
    let mut fx = fixture(
        "float-small-windows: false\nworkspace-assignments:\n  - id: Example\n    monitor: {key: port-b, name: B}\n",
    );
    let id = WindowId::new(4);
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(id, example_metadata());
    *fx.shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    fx.push_event(BackendEvent::WindowAppeared(id));
    fx.shared.take();

    let mut requests = fx.tick();
    // Publish the successful move before the next observation. A stale source frame is a retry case.
    let mut landed = arriving_snapshot();
    *landed.windows.last_mut().unwrap() = window(4, SCREEN_B, rect(1000, 0, 300, 300));
    *fx.shared.inventory.lock().unwrap() = Some(landed);
    requests.extend(fx.tick());
    requests.extend(fx.tick());

    let moves = requests
        .iter()
        .filter(|line| *line == "geometry:4:1000,0,300x300")
        .count();
    assert_eq!(
        moves, 1,
        "the destination request was not issued once: {requests:?}"
    );
}

#[test]
fn a_monitor_move_gives_up_before_the_window_joins_its_source_layout() {
    let mut fx = fixture(
        "float-small-windows: false\nworkspace-assignments:\n  - id: Example\n    monitor: {key: port-b, name: B}\n",
    );
    let id = WindowId::new(4);
    let clock = fx.manual_clock();
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(id, example_metadata());
    *fx.shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    fx.push_event(BackendEvent::WindowAppeared(id));
    fx.shared.take();
    let policy = RetryPolicy::default();
    let mut joined = false;
    for _ in 0..policy.max_attempts + 3 {
        let sent = fx.tick();
        let state = fx.session.state();
        let tiled = state.is_window_tiled(state.window(id).unwrap());
        if !tiled {
            assert!(!joined, "the window reentered the destination queue");
            assert!(
                !sent
                    .iter()
                    .any(|line| line.starts_with("geometry:1:") || line.starts_with("geometry:2:")),
                "{sent:?}"
            );
        }
        joined |= tiled;
        clock.advance(policy.settle_timeout * 2);
    }
    assert!(
        joined,
        "the source layout never admitted the window after give-up"
    );
}

#[test]
fn a_sticky_window_receives_neither_destination_move() {
    let mut fx = fixture(
        "workspace-assignments:\n  - id: Example\n    workspace: 2\n    monitor: {key: port-b, name: B}\n",
    );
    let id = WindowId::new(4);
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(id, example_metadata());
    let mut arriving = arriving_snapshot();
    arriving.windows.last_mut().unwrap().membership = tessera_core::observed::WindowMembership::All;
    *fx.shared.inventory.lock().unwrap() = Some(arriving);
    fx.shared.take();
    fx.push_event(BackendEvent::WindowAppeared(id));
    fx.handle(Input::Tick).unwrap();
    let sent = fx.shared.take();
    assert!(
        !sent
            .iter()
            .any(|line| line.starts_with("geometry:4:") || line.starts_with("workspace:4:")),
        "{sent:?}"
    );
}

/// The monitor shows the same windows on every workspace, so the rule cannot act: nothing is sent,
/// and the diagnostics say why. Nobody asked for the move just now, so no message is shown.
#[test]
fn a_rule_leaves_a_window_alone_that_no_workspace_can_take() {
    let mut fx = fixture("workspace-assignments:\n  - id: Example\n    workspace: 2\n");
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(4), example_metadata());
    fx.shared.spanning.lock().unwrap().insert(SCREEN_A);
    *fx.shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(4)));
    let handled = fx.session.handle(Input::Tick);
    handled.result.unwrap();
    assert!(handled.feedback.is_empty(), "{:?}", handled.feedback);
    assert!(fx.session.state().window(WindowId::new(4)).is_some());
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|line| line.starts_with("workspace:")),
        "{log:?}"
    );
    let summary = preferences_model(&fx.session).debug.diagnostic_summary;
    let rows = summary.unwrap().workspace_assignment_diagnostics;
    let rows: Vec<_> = rows.iter().map(|row| row.message_id).collect();
    assert_eq!(
        rows,
        [tessera_i18n::ids::UI_DEBUG_WORKSPACE_ASSIGNMENT_WITHOUT_WORKSPACES]
    );
}

#[test]
fn a_window_matching_a_rule_arrives_on_the_target_workspace() {
    let mut fx = fixture("workspace-assignments:\n  - id: Example\n    workspace: 2\n");
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        tessera_backend::facets::WindowMetadata {
            title: "Example title".into(),
            instance: "example".into(),
            ..example_metadata()
        },
    );
    *fx.shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(effective_workspace(fx.session.state(), WindowId::new(4)), 2);
    assert!(fx.shared.take().iter().any(|line| line == "workspace:4:2"));
    // Submitting a move is not confirmation. The backend still reports 0:
    // the move is a divergence when sent, then awaits its deadline.
    assert!(
        fx.session
            .divergences()
            .iter()
            .any(|d| d.window == WindowId::new(4)
                && matches!(
                    d.kind,
                    tessera_core::conciliation::DivergenceKind::WrongWorkspace { .. }
                ))
    );
    for _ in 0..2 {
        fx.handle(Input::Tick).unwrap();
        assert!(
            fx.session
                .last_reconciliation()
                .pending
                .contains(&WindowId::new(4))
        );
    }
    assert!(!fx.shared.take().iter().any(|line| line == "workspace:4:2"));
    let mut confirmed = arriving_snapshot();
    confirmed.windows.last_mut().unwrap().membership = tessera_core::WorkspaceId::new(2).into();
    *fx.shared.inventory.lock().unwrap() = Some(confirmed);
    fx.handle(Input::Tick).unwrap();
    assert!(
        !fx.session
            .divergences()
            .iter()
            .any(|d| d.window == WindowId::new(4))
    );
    // After acknowledgment a manual move is respected, not reassigned forever.
    *fx.shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    fx.handle(Input::Tick).unwrap();
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .observed
            .membership
            .workspace_or(fx.session.state().workspace)
            .raw(),
        0
    );
}

#[test]
fn a_window_already_on_the_target_produces_no_effect() {
    let mut initial = snapshot();
    initial
        .windows
        .push(window(4, SCREEN_A, rect(0, 0, 300, 300)));
    let mut fx = fixture_with(
        "workspace-assignments:\n  - id: Example\n    workspace: 0\n",
        Some(initial),
    );
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(4), example_metadata());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.handle(Input::Tick).unwrap();
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|line| line.starts_with("workspace:4:"))
    );
}

#[test]
fn a_window_beyond_workspace_topology_is_left_alone_and_reported() {
    let mut fx = fixture("workspace-assignments:\n  - id: Example\n    workspace: 99\n");
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(4), example_metadata());
    *fx.shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .observed
            .membership
            .workspace_or(fx.session.state().workspace)
            .raw(),
        0
    );
    assert!(
        fx.shared
            .take()
            .iter()
            .all(|line| !line.starts_with("workspace:4:"))
    );
    assert_eq!(assignment_warning_windows(&fx), ["0x00000004"]);
}

/// The windows named by the assignment warnings of the Debug tab.
fn assignment_warning_windows(fx: &Fixture) -> Vec<String> {
    tessera_app::wiring::preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .expect("the session reports a diagnostic summary")
        .workspace_assignment_diagnostics
        .iter()
        .filter_map(|row| {
            row.args
                .iter()
                .find_map(|(name, value)| (*name == "window").then(|| value.clone()))
        })
        .collect()
}

/// Shows the default inventory plus `windows`, all of class `Example`, and
/// reports which of them appeared and which disappeared.
fn show_example_windows(fx: &mut Fixture, windows: &[u64], appeared: &[u64], gone: &[u64]) {
    let mut inventory = snapshot();
    for id in windows {
        fx.shared
            .metadata
            .lock()
            .unwrap()
            .insert(WindowId::new(*id), example_metadata());
        inventory
            .windows
            .push(window(*id, SCREEN_A, rect(0, 0, 300, 300)));
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let mut events = fx.shared.events.lock().unwrap();
    events.extend(
        appeared
            .iter()
            .map(|id| BackendEvent::WindowAppeared(WindowId::new(*id))),
    );
    events.extend(
        gone.iter()
            .map(|id| BackendEvent::WindowDisappeared(WindowId::new(*id))),
    );
    drop(events);
    fx.tick();
}

#[test]
fn a_closed_window_takes_its_assignment_warning_with_it() {
    let mut fx = fixture("workspace-assignments:\n  - id: Example\n    workspace: 99\n");
    show_example_windows(&mut fx, &[4, 5], &[4, 5], &[]);
    assert_eq!(
        assignment_warning_windows(&fx),
        ["0x00000004", "0x00000005"]
    );

    show_example_windows(&mut fx, &[5], &[], &[4]);
    assert_eq!(assignment_warning_windows(&fx), ["0x00000005"]);

    // Windows that come and go leave nothing behind: the list never names
    // more windows than are open.
    for id in 6..56 {
        show_example_windows(&mut fx, &[5, id], &[id], &[]);
        assert_eq!(assignment_warning_windows(&fx).len(), 2, "window {id}");
        show_example_windows(&mut fx, &[5], &[], &[id]);
        assert_eq!(
            assignment_warning_windows(&fx),
            ["0x00000005"],
            "window {id}"
        );
    }
}

#[test]
fn a_title_refined_rule_applies_to_a_new_window() {
    let mut fx = fixture(
        "workspace-assignments:\n  - id: Example\n    window-titles: [Invoice *]\n    workspace: 1\n",
    );
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        tessera_backend::facets::WindowMetadata {
            title: "Invoice April".into(),
            ..example_metadata()
        },
    );
    *fx.shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.handle(Input::Tick).unwrap();
    assert_eq!(effective_workspace(fx.session.state(), WindowId::new(4)), 1);
}

#[test]
fn sticky_windows_are_never_moved_by_assignment_rules() {
    let mut fx = fixture("workspace-assignments:\n  - id: Example\n    workspace: 2\n");
    let mut incoming = window(4, SCREEN_A, rect(0, 0, 300, 300));
    incoming.state.sticky = tessera_core::observed::Observed::Known(true);
    incoming.membership = tessera_core::observed::WindowMembership::All;
    let mut next = snapshot();
    next.windows.push(incoming);
    *fx.shared.inventory.lock().unwrap() = Some(next);
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(4), example_metadata());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.handle(Input::Tick).unwrap();
    assert!(
        fx.shared
            .take()
            .iter()
            .all(|line| !line.starts_with("workspace:4:"))
    );
}

/// The default inventory plus window 4 on workspace 0, large enough to be
/// tiled (smaller windows float by `float-small-windows`).
fn arriving_tileable_snapshot() -> Snapshot {
    let mut next = snapshot();
    next.windows.push(window(4, SCREEN_A, rect(0, 0, 600, 600)));
    next
}

/// Window 4 (`Example`) appears on workspace 0, under a rule that sends it to
/// workspace 2.
fn assigned_window_appears() -> Fixture {
    let fx = fixture("workspace-assignments:\n  - id: Example\n    workspace: 2\n");
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        tessera_backend::facets::WindowMetadata {
            title: "Example title".into(),
            instance: "example".into(),
            ..example_metadata()
        },
    );
    *fx.shared.inventory.lock().unwrap() = Some(arriving_tileable_snapshot());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx
}

fn workspace_of_four(fx: &Fixture) -> u32 {
    effective_workspace(fx.session.state(), WindowId::new(4))
}

#[test]
fn an_assigned_window_the_wm_does_not_move_is_retried_then_reported() {
    use tessera_core::conciliation::{Divergence, DivergenceKind};
    use tessera_core::model::WorkspaceId as CoreWorkspaceId;
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();

    let mut moves = count(&fx.tick(), "workspace:4:2");
    assert_eq!(moves, 1);
    moves += count(&fx.tick(), "workspace:4:2");
    assert_eq!(moves, 1, "the move waits for its deadline");
    clock.advance(RetryPolicy::default().settle_timeout);
    moves += count(&fx.tick(), "workspace:4:2");
    assert_eq!(moves, 2);

    clock.advance(RetryPolicy::default().settle_timeout);
    let given_up = Divergence {
        window: WindowId::new(4),
        kind: DivergenceKind::WrongWorkspace {
            expected: CoreWorkspaceId::new(2),
            observed: CoreWorkspaceId::new(0),
        },
        attempts: 2,
        exhausted: true,
    };
    for tick in 0..5 {
        moves += count(&fx.tick(), "workspace:4:");
        assert_eq!(moves, 2, "tick {tick}");
        assert!(
            fx.session
                .last_reconciliation()
                .divergences
                .contains(&given_up),
            "tick {tick}: {:?}",
            fx.session.last_reconciliation()
        );
        // Given up, the next observation decides where the window is again.
        if tick > 0 {
            assert_eq!(workspace_of_four(&fx), 0, "tick {tick}");
        }
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
}

#[test]
fn an_assigned_window_is_not_tiled_on_its_old_workspace_while_the_move_is_pending() {
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();
    let mut sent = fx.tick();
    assert_eq!(count(&sent, "workspace:4:2"), 1, "{sent:?}");
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout / 4);
        sent.extend(fx.tick());
        assert_eq!(workspace_of_four(&fx), 2);
    }
    assert_eq!(count(&sent, "geometry:4:"), 0, "{sent:?}");
    assert!(
        !fx.session
            .state()
            .placements_for_output(
                fx.session
                    .state()
                    .window(WindowId::new(4))
                    .unwrap()
                    .output()
            )
            .unwrap()
            .iter()
            .any(|placement| placement.window == WindowId::new(4))
    );
}

#[test]
fn a_window_the_user_moves_after_arrival_is_adopted() {
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();
    assert_eq!(count(&fx.tick(), "workspace:4:2"), 1);
    let mut arrived = arriving_tileable_snapshot();
    arrived.windows.last_mut().unwrap().membership = tessera_core::WorkspaceId::new(2).into();
    *fx.shared.inventory.lock().unwrap() = Some(arrived.clone());
    fx.tick();
    let last = fx.session.last_reconciliation();
    assert!(last.corrections.is_empty() && last.divergences.is_empty() && last.pending.is_empty());

    // The user takes it to workspace 1.
    arrived.windows.last_mut().unwrap().membership = tessera_core::WorkspaceId::new(1).into();
    *fx.shared.inventory.lock().unwrap() = Some(arrived);
    let mut sent = Vec::new();
    for _ in 0..4 {
        sent.extend(fx.tick());
        let reconciliation = fx.session.last_reconciliation();
        assert!(
            reconciliation
                .divergences
                .iter()
                .all(|divergence| divergence.window != WindowId::new(4)),
            "{reconciliation:?}"
        );
        assert!(!reconciliation.pending.contains(&WindowId::new(4)));
        assert_eq!(workspace_of_four(&fx), 1);
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
    assert_eq!(count(&sent, "workspace:4:"), 0, "{sent:?}");
}

#[test]
fn a_window_that_vanishes_mid_order_is_forgotten() {
    let mut fx = assigned_window_appears();
    let clock = fx.manual_clock();
    // Window 5 has no rule: it only gets a frame order, still unsatisfied.
    let mut inventory = arriving_tileable_snapshot();
    inventory
        .windows
        .push(window(5, SCREEN_A, rect(20, 20, 600, 600)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(5)));
    let sent = fx.tick();
    // Window 4 has a workspace order outstanding, window 5 a frame order.
    assert_eq!(count(&sent, "workspace:4:2"), 1, "{sent:?}");
    assert_eq!(count(&sent, "geometry:5:"), 1, "{sent:?}");

    // Both windows close before their orders are satisfied.
    inventory
        .windows
        .retain(|info| !matches!(info.window.raw(), 4 | 5));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    for window in [4, 5] {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowDisappeared(WindowId::new(window)));
    }
    let mut after = fx.tick();
    for _ in 0..4 {
        clock.advance(RetryPolicy::default().settle_timeout * 2);
        after.extend(fx.tick());
    }

    // The orders died with the windows: nothing is sent, and no `Missing`
    // divergence or awaited request lingers for them.
    assert_eq!(count(&after, "workspace:4:"), 0, "{after:?}");
    assert_eq!(count(&after, "geometry:4:"), 0, "{after:?}");
    assert_eq!(count(&after, "geometry:5:"), 0, "{after:?}");
    assert!(fx.session.state().window(WindowId::new(4)).is_none());
    assert!(fx.session.state().window(WindowId::new(5)).is_none());
    let reconciliation = fx.session.last_reconciliation();
    assert_eq!(reconciliation.divergences, vec![]);
    assert_eq!(reconciliation.pending, vec![]);
    assert!(
        reconciliation.corrections.is_empty()
            && reconciliation.divergences.is_empty()
            && reconciliation.pending.is_empty(),
        "{reconciliation:?}"
    );
}

/// The user throws the active window (1) to workspace 2 and stays with it.
fn throw_window_one_to_workspace_two(fx: &mut Fixture) -> Vec<String> {
    fx.handle(tessera_app::wiring::Input::Command(
        tessera_core::Command::ThrowWorkspace(tessera_core::commands::WorkspaceTarget::Index(2)),
    ))
    .map(drop)
    .unwrap();
    fx.shared.take()
}

fn workspace_of_one(fx: &Fixture) -> u32 {
    effective_workspace(fx.session.state(), WindowId::new(1))
}

#[test]
fn a_throw_the_wm_ignores_is_retried_then_reported() {
    use tessera_core::conciliation::{Divergence, DivergenceKind};
    use tessera_core::model::WorkspaceId as CoreWorkspaceId;
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    let mut sent = throw_window_one_to_workspace_two(&mut fx);
    // The move goes out before the activation, as before the conciliator.
    let move_at = sent.iter().position(|line| line == "workspace:1:2");
    let activate_at = sent.iter().position(|line| line == "activate:2");
    assert!(move_at.is_some() && move_at < activate_at, "{sent:?}");

    // The fake window manager never moves the window.
    sent.extend(fx.tick());
    assert_eq!(count(&sent, "workspace:1:2"), 1, "{sent:?}");
    assert_eq!(workspace_of_one(&fx), 2, "the throw is pending");
    clock.advance(RetryPolicy::default().settle_timeout);
    sent.extend(fx.tick());
    assert_eq!(count(&sent, "workspace:1:2"), 2, "{sent:?}");

    clock.advance(RetryPolicy::default().settle_timeout);
    let given_up = Divergence {
        window: WindowId::new(1),
        kind: DivergenceKind::WrongWorkspace {
            expected: CoreWorkspaceId::new(2),
            observed: CoreWorkspaceId::new(0),
        },
        attempts: 2,
        exhausted: true,
    };
    for tick in 0..4 {
        sent.extend(fx.tick());
        assert_eq!(count(&sent, "workspace:1:"), 2, "tick {tick}: {sent:?}");
        assert!(
            fx.session
                .last_reconciliation()
                .divergences
                .contains(&given_up),
            "tick {tick}: {:?}",
            fx.session.last_reconciliation()
        );
        // Given up, the observation decides where the window is again.
        if tick > 0 {
            assert_eq!(workspace_of_one(&fx), 0, "tick {tick}");
        }
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
}

#[test]
fn a_throw_that_lands_then_a_later_user_move_is_adopted() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    let sent = throw_window_one_to_workspace_two(&mut fx);
    assert_eq!(count(&sent, "workspace:1:2"), 1, "{sent:?}");

    // The window manager moves it, and the user follows it there.
    let mut inventory = snapshot();
    inventory.workspace = tessera_core::WorkspaceId::new(2);
    inventory.windows[0].membership = tessera_core::WorkspaceId::new(2).into();
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.tick();
    assert_eq!(workspace_of_one(&fx), 2);

    // Later the user takes it to workspace 1.
    inventory.windows[0].membership = tessera_core::WorkspaceId::new(1).into();
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    let mut after = Vec::new();
    for _ in 0..4 {
        after.extend(fx.tick());
        let reconciliation = fx.session.last_reconciliation();
        assert!(
            reconciliation
                .divergences
                .iter()
                .all(|divergence| divergence.window != WindowId::new(1)),
            "{reconciliation:?}"
        );
        assert_eq!(workspace_of_one(&fx), 1);
        clock.advance(RetryPolicy::default().settle_timeout * 2);
    }
    assert_eq!(count(&after, "workspace:1:"), 0, "{after:?}");
}

#[test]
fn throwing_again_after_a_given_up_throw_sends_the_move_again() {
    let mut fx = fixture("layouts: [tall]\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    // The fake window manager never moves the window: the throw is sent,
    // retried, and given up.
    let mut sent = throw_window_one_to_workspace_two(&mut fx);
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        sent.extend(fx.tick());
    }
    assert_eq!(count(&sent, "workspace:1:2"), 2, "{sent:?}");
    assert_eq!(workspace_of_one(&fx), 0, "given up");

    // The user throws it again: a new request, with a fresh budget.
    let again = throw_window_one_to_workspace_two(&mut fx);
    assert_eq!(count(&again, "workspace:1:2"), 1, "{again:?}");
    assert_eq!(workspace_of_one(&fx), 2);
}

/// How many HUD messages waiting now announce that window 1 was not placed.
fn not_placed_one(fx: &mut Fixture) -> usize {
    let app = tessera_ui::preferences::window_code(WindowId::new(1));
    let text = tessera_ui::hud_text(
        tessera_ui::HudMessage::WindowNotPlaced { app: &app },
        fx.session.localizer(),
    );
    fx.take_feedback()
        .iter()
        .filter(|message| **message == text)
        .count()
}

#[test]
fn a_repeated_throw_that_is_given_up_again_is_announced_again_once() {
    let mut fx =
        fixture("layouts: [tall]\ntiling-enabled: false\nfollow-space-thrown-windows: true\n");
    let clock = fx.manual_clock();
    // The fake window manager never moves the window: the throw is sent,
    // retried, and given up. The HUD says so once. Tiling is off, so the
    // throw is the only order of the window.
    throw_window_one_to_workspace_two(&mut fx);
    assert_eq!(not_placed_one(&mut fx), 0, "the throw is still pending");
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        fx.tick();
    }
    assert_eq!(workspace_of_one(&fx), 0, "given up");
    assert_eq!(not_placed_one(&mut fx), 1, "the give-up is announced");
    for tick in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        fx.tick();
        assert_eq!(not_placed_one(&mut fx), 0, "tick {tick} repeats nothing");
    }

    // The same throw again: the same order value, a new issue. Given up a
    // second time, it is announced again, once.
    throw_window_one_to_workspace_two(&mut fx);
    assert_eq!(not_placed_one(&mut fx), 0, "the new throw is pending");
    for _ in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        fx.tick();
    }
    assert_eq!(workspace_of_one(&fx), 0, "given up again");
    assert_eq!(
        not_placed_one(&mut fx),
        1,
        "the repeated throw's give-up is announced"
    );
    for tick in 0..3 {
        clock.advance(RetryPolicy::default().settle_timeout);
        fx.tick();
        assert_eq!(not_placed_one(&mut fx), 0, "tick {tick} repeats nothing");
    }
}

fn example_metadata() -> tessera_backend::facets::WindowMetadata {
    app_metadata("x", "Example", "x")
}

/// The default inventory shows three workspaces (0 to 2): workspace 3 is the
/// first one the desktop does not have.
#[test]
fn a_rule_naming_the_first_workspace_the_desktop_lacks_is_reported_not_ordered() {
    let mut fx = fixture("workspace-assignments:\n  - id: Example\n    workspace: 3\n");
    fx.shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(4), example_metadata());
    *fx.shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.handle(Input::Tick).unwrap();
    assert!(
        fx.shared
            .take()
            .iter()
            .all(|line| !line.starts_with("workspace:4:"))
    );
    assert_eq!(assignment_warning_windows(&fx), ["0x00000004"]);
}

/// A window that is already open when the session starts has not "arrived":
/// the assignment rules never move it, not even on the tick that follows.
#[test]
fn a_window_open_before_the_session_started_is_never_assigned() {
    let shared = std::sync::Arc::new(Shared::default());
    *shared.inventory.lock().unwrap() = Some(arriving_snapshot());
    shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(4), example_metadata());
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(
        &config,
        "workspace-assignments:\n  - id: Example\n    workspace: 2\n",
    )
    .unwrap();
    let mut session = reopen(&config, &shared);
    session.handle(Input::Tick).result.unwrap();
    assert!(
        shared
            .take()
            .iter()
            .all(|line| !line.starts_with("workspace:4:"))
    );
    assert_eq!(
        session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .observed
            .membership
            .workspace_or(session.state().workspace)
            .raw(),
        0
    );
}

// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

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

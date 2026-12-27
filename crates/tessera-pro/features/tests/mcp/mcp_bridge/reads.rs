// SPDX-License-Identifier: Elastic-2.0
use super::*;

#[test]
fn resync_required_rejects_mutations() {
    use tessera_backend::{BackendEvent, SessionInvalidation};
    use tessera_core::SessionEpoch;
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: SessionInvalidation::IntegrationLost,
        });
    fx.tick();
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
        Outcome::Rejected {
            code: RejectCode::ResyncRequired,
            detail: None
        }
    );
}

#[test]
fn dropped_reply_channel_does_not_panic_or_leak() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let t0 = Instant::now();
    let reply = mutate(
        &mut fx,
        &mut ops,
        Command::SetWindowSticky {
            window: W1,
            sticky: true,
        },
        t0,
    );
    drop(reply);
    tick(&mut fx, &mut ops, t0 + Duration::from_millis(100));
    assert_eq!(ops.next_deadline(), None, "the abandoned op is discarded");
}

#[test]
fn fail_all_answers_every_pending_op() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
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
    ops.fail_all(&fx.session, UnconfirmedReason::ConnectionClosed);
    assert_eq!(
        outcome(reply.try_recv().unwrap()),
        Outcome::Unconfirmed {
            reason: UnconfirmedReason::ConnectionClosed,
            windows: vec![],
            detail: None
        }
    );
}

#[test]
fn reads_answer_in_the_same_tick() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    fx.tick();
    let mut ops = PendingOps::default();
    let now = Instant::now();

    match submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadWindows),
        now,
    )
    .try_recv()
    .unwrap()
    {
        Response::Windows(windows) => assert_eq!(windows.len(), 3),
        other => panic!("{other:?}"),
    }
    match submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadState),
        now,
    )
    .try_recv()
    .unwrap()
    {
        Response::State(state) => assert_eq!(state.window_count, 3),
        other => panic!("{other:?}"),
    }
    match submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadActiveWindow),
        now,
    )
    .try_recv()
    .unwrap()
    {
        Response::ActiveWindow(Some(window)) => assert_eq!(window.id, 1),
        other => panic!("{other:?}"),
    }
}

/// With an independent layout per output, the tiling state reports the layout
/// and ratio in force on the output the user is on, as the tray marks it.
#[test]
fn tiling_state_reports_the_active_output_layout_when_outputs_are_independent() {
    let mut inventory = snapshot();
    inventory.active_window = Some(WindowId::new(3)); // on SCREEN_B
    let mut fx = fixture_with(CONFIG, Some(inventory));
    fx.tick();
    for command in [
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        Command::SelectLayout(LayoutId::Wide),
        Command::SetMainPaneRatio(0.7),
    ] {
        fx.handle(tessera_app::wiring::Input::Command(command))
            .map(drop)
            .unwrap();
    }
    // The shared slot keeps the layout the other output still uses.
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
    let mut ops = PendingOps::default();

    match submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadState),
        Instant::now(),
    )
    .try_recv()
    .unwrap()
    {
        Response::State(state) => {
            assert_eq!(state.layout, LayoutId::Wide.key());
            assert_eq!(state.main_ratio, 0.7);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn rules_and_config_are_answered_from_the_session() {
    let mut fx = fixture_with(
        "layouts: [tall]\nfloating:\n  - id: firefox\n    window-titles: [Secret]\nworkspace-assignments:\n  - id: firefox\n    workspace: 2\n    window-titles: [PrivateDraft]\n    monitor: {key: foreign-serial-key, name: Studio}\nmcp-enabled: true\n",
        Some(snapshot()),
    );
    let mut ops = PendingOps::default();
    let now = Instant::now();
    let rules = submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadRules),
        now,
    )
    .try_recv()
    .unwrap();
    match rules {
        Response::Rules(view) => {
            let value = serde_json::to_value(&view).unwrap();
            assert_eq!(value["floating"][0]["id"], "firefox");
            assert_eq!(value["floating"][0]["window_titles"][0], "<redacted>");
            assert!(!value.to_string().contains("Secret"), "{value}");
            let assignment = &value["monitor_assignments"][0];
            assert_eq!(assignment["workspace"], 2);
            assert_eq!(assignment["monitor"], "Studio");
            assert_eq!(assignment["monitor_status"], "disconnected");
            assert_eq!(assignment["window_titles"][0], "<redacted>");
            assert!(!value.to_string().contains("foreign-serial-key"));
            assert!(!value.to_string().contains("PrivateDraft"));
        }
        other => panic!("{other:?}"),
    }
    match submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadConfig),
        now,
    )
    .try_recv()
    .unwrap()
    {
        Response::Json(value) => assert_eq!(value["mcp-enabled"], true),
        other => panic!("{other:?}"),
    }
}

/// `list_outputs` answers the backend's output names through the bridge (the
/// cleaning of the text is `tessera-mcp`'s, tested there).
#[test]
fn list_outputs_answers_the_names_the_backend_reports() {
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut ops = PendingOps::default();
    let outputs = match submit(
        &mut fx,
        &mut ops,
        Request::Read(tessera_control::ReadRequest::ReadOutputs),
        Instant::now(),
    )
    .try_recv()
    .unwrap()
    {
        Response::Json(outputs) => outputs,
        other => panic!("outputs answer as JSON, got {other:?}"),
    };
    let names: Vec<&str> = outputs
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"B"), "{names:?}");
}

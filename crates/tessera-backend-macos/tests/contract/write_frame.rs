// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

// ── 5. Reread confirmation returns Applied or Partial ──────────────────────

#[test]
fn geometry_request_returns_applied_only_when_reread_matches() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);

    let win_id = WindowId::new(301);
    let initial_rect = Rect::new(100, 100, 800, 600).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));

    let fake_clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), fake_clock.clone());

    // Advance fake clock by 10ms to verify timestamp injection
    fake_clock.advance(Duration::from_millis(10));

    let target = Rect::new(200, 150, 1000, 700).expect("target");
    let outcome = session.request(win_id, target).expect("request ok");

    match outcome {
        OperationResult::Applied { observed, at } => {
            assert_eq!(observed.window, win_id);
            assert_eq!(observed.requested, target);
            assert_eq!(observed.effective, target);
            assert_eq!(observed.status, GeometryStatus::Applied);
            assert_eq!(at, fake_clock.now());
        }
        other => panic!("expected OperationResult::Applied, got {other:?}"),
    }
}

#[test]
fn geometry_request_returns_partial_when_reread_diverges_clamped() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);

    let win_id = WindowId::new(302);
    let initial_rect = Rect::new(100, 100, 800, 600).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));

    // Impose maximum size constraints on the window (e.g. app clamps max width to 900)
    client.set_window_size_constraints(win_id, None, Some((900, 1200)));

    let fake_clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), fake_clock.clone());

    let target = Rect::new(200, 150, 1200, 700).expect("target exceeding max width");
    let result = session.request(win_id, target).expect("request ok");
    let OperationResult::Partial {
        observed: Some(outcome),
        ..
    } = result
    else {
        panic!("a clamp seen by the first reread is answered at once, got {result:?}");
    };
    assert!(
        geometry_outcome::reconciled(session.events().expect("drain")).is_empty(),
        "the clamp is answered once, to the request"
    );
    assert_eq!(outcome.window, win_id);
    assert_eq!(outcome.requested, target);
    // Effective width was clamped to 900
    assert_eq!(outcome.effective.width(), 900);
    assert_eq!(outcome.effective.height(), 700);
    assert_eq!(outcome.status, GeometryStatus::Clamped);
}

/// The app's `send_frame` asks `geometry_submit` first and falls back to `geometry_request` on
/// `UnsupportedOperation`. The adapter must take the fallback: `submit` returns `()`, so the
/// clamp would never reach the conciliator; the request answers it instead.
#[test]
fn a_clamp_reaches_the_caller_through_the_session_dispatch() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let win_id = WindowId::new(303);
    client.add_window(make_test_window(
        win_id,
        Rect::new(100, 100, 800, 600).expect("initial rect"),
        true,
        true,
    ));
    client.set_window_size_constraints(win_id, None, Some((900, 1200)));
    let factory: &'static MacOsAxFactory<MockAxClient> =
        Box::leak(Box::new(MacOsAxFactory::new(client.clone())));
    let session = BackendRegistry::new()
        .register(factory)
        .select(Some(factory.id()))
        .expect("the trusted mock opens a session");
    let target = Rect::new(200, 150, 1200, 700).expect("target exceeding max width");

    let submitted = session
        .geometry_submit()
        .and_then(|facet| facet.submit(win_id, target));
    assert!(
        matches!(submitted, Err(BackendError::UnsupportedOperation { .. })),
        "a synchronous adapter must not take the submit path, got {submitted:?}"
    );

    let outcome = session
        .geometry_request()
        .and_then(|facet| facet.request(win_id, target))
        .expect("request ok");
    assert!(
        matches!(
            outcome,
            OperationResult::Partial {
                observed: Some(tessera_backend::facets::GeometryOutcome {
                    status: GeometryStatus::Clamped,
                    ..
                }),
                ..
            }
        ),
        "got {outcome:?}"
    );
    assert!(session.next_deadline().is_none(), "nothing is owed");
}

// ── 6. MacOsAxFactory Probe and Selection ───────────────────────────────────

#[test]
fn factory_probe_and_serves_contract() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let factory = MacOsAxFactory::new(client.clone());

    let probe = factory.probe();
    assert!(probe.is_available());
    assert!(probe.operations().contains(BackendOperation::WindowMove));
    assert!(probe.operations().contains(BackendOperation::WindowResize));

    // Untrusted probe
    client.set_trusted(false);
    let untrusted_probe = factory.probe();
    assert!(untrusted_probe.is_available());
    assert!(
        !untrusted_probe
            .operations()
            .contains(BackendOperation::WindowMove)
    );

    // Serves facts
    let mac_facts = SessionFacts::default()
        .with_desktop(Some("macOS"))
        .with_session_type(Some("macOS"));
    assert!(factory.serves(&mac_facts));

    let x11_facts = SessionFacts::default()
        .with_desktop(Some("XFCE"))
        .with_session_type(Some("x11"))
        .with_display(Some(":0"));
    assert!(!factory.serves(&x11_facts));
}

#[test]
fn an_untrusted_probe_reports_a_typed_degradation_reason() {
    use tessera_backend::registry::DegradedReason;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(false);
    let probe = MacOsAxFactory::new(client.clone()).probe();
    assert_eq!(
        probe.degraded_operations(),
        [
            (
                BackendOperation::WindowMove,
                DegradedReason::InputControlPermissionMissing
            ),
            // Untrusted, every `AXWindows` read answers "API disabled": the inspection errors
            // with `PermissionRequired` instead of listing, so the report must not call it native.
            (
                BackendOperation::WindowInspect,
                DegradedReason::InputControlPermissionMissing
            ),
        ]
    );

    client.set_trusted(true);
    assert!(
        MacOsAxFactory::new(client)
            .probe()
            .degraded_operations()
            .is_empty()
    );
}

#[test]
fn a_minimized_window_can_be_focused_without_settable_ax_main() {
    use tessera_backend::facets::WindowFocusRequest;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let id = WindowId::new(103);
    let mut window = make_test_window(id, Rect::new(100, 100, 500, 400).unwrap(), true, true);
    window.settable_attributes.remove(&AxAttribute::Main);
    window.minimized = true;
    window.focused = false;
    window.focused_in_app = false;
    client.add_window(window);

    let session = MacOsAxSession::new(client.clone());
    assert!(matches!(
        session.focus(id),
        Ok(OperationResult::Applied { .. })
    ));
    let window = client.window(id).unwrap();
    assert!(!window.minimized);
    assert!(window.focused);
}

#[test]
fn an_unsettable_minimized_attribute_returns_unsupported() {
    use tessera_backend::facets::WindowMinimize;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let win_id = WindowId::new(104);
    let mut snap = make_test_window(
        win_id,
        Rect::new(100, 100, 500, 400).expect("frame"),
        true,
        true,
    );
    snap.settable_attributes.remove(&AxAttribute::Minimized);
    client.add_window(snap);

    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let result = session
        .minimize_window(win_id)
        .expect("should return Ok(OperationResult::Unsupported)");
    assert_eq!(
        result,
        OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent,
        }
    );
    assert_eq!(client.write_count(), 0);
}

#[test]
fn write_frame_emits_size_position_size_and_disables_enhanced_ui_with_restore() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);

    let win_id = WindowId::new(200);
    let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));
    // Application currently has AXEnhancedUserInterface = true (e.g. VoiceOver active)
    client.set_mock_enhanced_ui(win_id, true);

    let target = Rect::new(50, 60, 800, 600).expect("target rect");
    client
        .write_frame(win_id, target)
        .expect("write_frame succeeds");

    let history = client.write_history();
    assert_eq!(
        history,
        vec![
            AxWriteAction::SetEnhancedUserInterface {
                window: win_id,
                enabled: false,
            },
            AxWriteAction::SetSize {
                window: win_id,
                width: 800,
                height: 600,
            },
            AxWriteAction::SetPosition {
                window: win_id,
                x: 50,
                y: 60,
            },
            AxWriteAction::SetSize {
                window: win_id,
                width: 800,
                height: 600,
            },
            AxWriteAction::SetEnhancedUserInterface {
                window: win_id,
                enabled: true,
            },
        ],
        "write_frame must follow: EUI off -> size -> position -> size -> EUI restored"
    );
}

#[test]
fn write_frame_without_enhanced_ui_writes_size_position_size_only() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);

    let win_id = WindowId::new(201);
    let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));
    client.set_mock_enhanced_ui(win_id, false);

    let target = Rect::new(50, 60, 800, 600).expect("target rect");
    client
        .write_frame(win_id, target)
        .expect("write_frame succeeds");

    let history = client.write_history();
    assert_eq!(
        history,
        vec![
            AxWriteAction::SetSize {
                window: win_id,
                width: 800,
                height: 600,
            },
            AxWriteAction::SetPosition {
                window: win_id,
                x: 50,
                y: 60,
            },
            AxWriteAction::SetSize {
                window: win_id,
                width: 800,
                height: 600,
            },
        ],
        "write_frame when EUI was false must not touch AXEnhancedUserInterface"
    );
}

#[test]
fn write_frame_restores_enhanced_ui_on_mutation_error() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);

    let win_id = WindowId::new(202);
    let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));
    client.set_mock_enhanced_ui(win_id, true);
    // Simulate mid-sequence failure on position write
    client.set_fail_position(true);

    let target = Rect::new(50, 60, 800, 600).expect("target rect");
    let err = client
        .write_frame(win_id, target)
        .expect_err("must propagate write error");
    assert_eq!(err, (AxError::Failure, BackendOperation::WindowMove));

    let history = client.write_history();
    assert_eq!(
        history,
        vec![
            AxWriteAction::SetEnhancedUserInterface {
                window: win_id,
                enabled: false,
            },
            AxWriteAction::SetSize {
                window: win_id,
                width: 800,
                height: 600,
            },
            AxWriteAction::SetEnhancedUserInterface {
                window: win_id,
                enabled: true,
            },
        ],
        "write_frame must restore AXEnhancedUserInterface even if a mutation fails"
    );
}

#[test]
fn write_frame_labels_either_size_write_window_resize_and_still_restores() {
    let win_id = WindowId::new(207);
    let eui = |enabled| AxWriteAction::SetEnhancedUserInterface {
        window: win_id,
        enabled,
    };
    let cases = [
        // The first size write fails before anything else is written.
        (0, vec![eui(false), eui(true)]),
        // The last size write fails after size and position went through.
        (
            1,
            vec![
                eui(false),
                AxWriteAction::SetSize {
                    window: win_id,
                    width: 800,
                    height: 600,
                },
                AxWriteAction::SetPosition {
                    window: win_id,
                    x: 50,
                    y: 60,
                },
                eui(true),
            ],
        ),
    ];
    for (failing_size_write, expected_history) in cases {
        let client = MockAxClient::new();
        let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
        client.add_window(make_test_window(win_id, initial_rect, true, true));
        client.set_mock_enhanced_ui(win_id, true);
        client.set_fail_size_write(failing_size_write);

        let target = Rect::new(50, 60, 800, 600).expect("target rect");
        let err = client
            .write_frame(win_id, target)
            .expect_err("the size write must fail");

        assert_eq!(
            err,
            (AxError::Failure, BackendOperation::WindowResize),
            "size write #{failing_size_write}"
        );
        assert_eq!(
            client.write_history(),
            expected_history,
            "size write #{failing_size_write}"
        );
    }
}
#[test]
fn refusal_after_partial_write_returns_partial_with_observed_frame() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let win_id = WindowId::new(208);
    let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));
    let session = MacOsAxSession::new(client.clone());

    // Make position write fail with permission denied after size write already succeeded
    client.set_position_error(Some(AxError::ApiDisabled));
    let target = Rect::new(50, 60, 800, 600).expect("target rect");
    let result = session.request(win_id, target).expect("request result");

    match result {
        OperationResult::Partial { observed, detail } => {
            assert_eq!(
                detail,
                tessera_backend::operation::DiagnosticCode::PermissionRequired
            );
            let outcome = observed.expect("observed frame in partial outcome");
            assert_eq!(outcome.window, win_id);
            assert_eq!(
                outcome.effective,
                Rect::new(10, 10, 800, 600).expect("effective rect")
            );
        }
        other => panic!("expected Partial, got {other:?}"),
    }
}

#[test]
fn write_frame_restores_enhanced_ui_on_unwind() {
    let client = MockAxClient::new();
    let win_id = WindowId::new(203);
    let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));
    client.set_mock_enhanced_ui(win_id, true);
    client.set_panic_on_size(true);

    let target = Rect::new(50, 60, 800, 600).expect("target rect");
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = client.write_frame(win_id, target);
    }));

    assert!(unwound.is_err(), "the injected panic must propagate");
    assert_eq!(
        client.write_history(),
        vec![
            AxWriteAction::SetEnhancedUserInterface {
                window: win_id,
                enabled: false,
            },
            AxWriteAction::SetEnhancedUserInterface {
                window: win_id,
                enabled: true,
            },
        ],
        "AXEnhancedUserInterface must be restored while the panic unwinds"
    );
}

#[test]
fn write_frame_logs_a_failed_restore_without_failing_the_write() {
    let client = MockAxClient::new();
    let win_id = WindowId::new(204);
    let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));
    client.set_mock_enhanced_ui(win_id, true);
    client.set_fail_restore_eui(true);

    let target = Rect::new(50, 60, 800, 600).expect("target rect");
    let (result, logs) = capture_tracing(|| client.write_frame(win_id, target));

    assert_eq!(
        result,
        Ok(()),
        "a failed restore must not fail a frame that was written"
    );
    assert!(
        logs.contains("WARN") && logs.contains("AXEnhancedUserInterface"),
        "a failed restore must be logged at warn, got: {logs}"
    );
}

/// The error a session request reports once `inject` makes one of its AX writes fail.
pub(crate) fn request_error_after(inject: impl FnOnce(&MockAxClient)) -> BackendError {
    let client = Arc::new(MockAxClient::new());
    let win_id = WindowId::new(205);
    let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));
    inject(&client);
    let session = MacOsAxSession::new(client);

    let target = Rect::new(50, 60, 800, 600).expect("target rect");
    session
        .request(win_id, target)
        .expect_err("the write must fail")
}

#[test]
fn session_request_labels_a_write_failure_by_the_failing_step() {
    for (err, expected) in [
        (
            request_error_after(|client| client.set_fail_size_write(0)),
            BackendOperation::WindowResize,
        ),
        (
            request_error_after(|client| client.set_fail_position(true)),
            BackendOperation::WindowMove,
        ),
    ] {
        assert!(
            matches!(&err, BackendError::Protocol { operation, .. } if *operation == expected),
            "{expected:?}: {err:?}"
        );
    }
}

/// Operation-timeout contract shared by every adapter: an app that does not answer in time
/// (`kAXErrorCannotComplete`) leaves the outcome unknown, not a plain error.
#[test]
fn an_ax_write_timeout_is_partial_confirmation_timeout() {
    let client = Arc::new(MockAxClient::new());
    let win_id = WindowId::new(206);
    let initial_rect = Rect::new(10, 10, 400, 300).expect("initial rect");
    client.add_window(make_test_window(win_id, initial_rect, true, true));
    client.set_position_error(Some(AxError::CannotComplete));
    let session = MacOsAxSession::new(client);

    let target = Rect::new(50, 60, 800, 600).expect("target rect");
    assert_eq!(
        session
            .request(win_id, target)
            .expect("a result, not an error"),
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout
        }
    );
}

/// Runs `f` under a `tracing` subscriber that records everything it logs.
pub(crate) fn capture_tracing<T>(f: impl FnOnce() -> T) -> (T, String) {
    use std::sync::Mutex;
    use tracing_subscriber::fmt::MakeWriter;

    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl MakeWriter<'_> for Buffer {
        type Writer = Buffer;

        fn make_writer(&self) -> Buffer {
            self.clone()
        }
    }

    let buffer = Buffer::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(buffer.clone())
        .with_ansi(false)
        .finish();
    let value = tracing::subscriber::with_default(subscriber, f);
    let logs = String::from_utf8_lossy(&buffer.0.lock().unwrap()).into_owned();
    (value, logs)
}

// ── Fixed-size windows: size is not settable, so only position may move ──

#[test]
fn a_fixed_size_window_same_size_move_writes_position_only() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let win_id = WindowId::new(320);
    let mut snap = make_test_window(
        win_id,
        Rect::new(100, 100, 500, 400).expect("frame"),
        true,
        true,
    );
    snap.settable_attributes.remove(&AxAttribute::Size);
    client.add_window(snap);

    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let target = Rect::new(300, 200, 500, 400).expect("target");
    let outcome = session.request(win_id, target).expect("request ok");

    match outcome {
        OperationResult::Applied { observed, .. } => {
            assert_eq!(observed.effective, target);
            assert_eq!(observed.status, GeometryStatus::Applied);
        }
        other => panic!("expected Applied for a same-size move, got {other:?}"),
    }
    assert_eq!(client.write_count(), 1, "only the position write may run");
}

#[test]
fn a_fixed_size_window_refuses_a_different_size_without_writing() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let win_id = WindowId::new(321);
    let mut snap = make_test_window(
        win_id,
        Rect::new(100, 100, 500, 400).expect("frame"),
        true,
        true,
    );
    snap.settable_attributes.remove(&AxAttribute::Size);
    client.add_window(snap);

    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let target = Rect::new(300, 200, 640, 480).expect("target");
    let outcome = session.request(win_id, target).expect("request ok");

    assert_eq!(
        outcome,
        OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent,
        }
    );
    assert_eq!(client.write_count(), 0);
}

#[test]
fn focus_cannot_report_success_when_restore_is_unsupported() {
    use tessera_backend::facets::WindowFocusRequest;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let mut target = ax_window(405);
    target.minimized = true;
    target.settable_attributes.insert(AxAttribute::Main);
    let id = target.window_id;
    client.add_window(target);
    let session = MacOsAxSession::new(client.clone());

    assert!(matches!(
        session.focus(id),
        Ok(OperationResult::Unsupported { .. })
    ));
    assert_eq!(client.write_count(), 0);
}

#[test]
fn minimized_target_with_stale_focus_is_restored_before_activation() {
    use tessera_backend::facets::WindowFocusRequest;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let mut target = ax_window(406);
    target.minimized = true;
    target.focused = true;
    target.focused_in_app = true;
    target
        .settable_attributes
        .extend([AxAttribute::Main, AxAttribute::Minimized]);
    let window = target.window_id;
    client.add_window(target);
    let session = MacOsAxSession::new(client.clone());

    assert!(matches!(
        session.focus(window),
        Ok(OperationResult::Applied { .. })
    ));
    assert_eq!(
        client.write_history(),
        [
            AxWriteAction::SetMinimized {
                window,
                minimized: false
            },
            AxWriteAction::SetFocused { window },
        ]
    );
}
#[test]
fn restored_window_is_not_applied_when_activation_is_refused() {
    use tessera_backend::facets::WindowFocusRequest;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    client.set_activation_refused(true);
    let mut front = ax_window(407);
    front.pid = Some(1);
    front.focused = true;
    front.focused_in_app = true;
    let mut target = ax_window(408);
    target.pid = Some(2);
    target.minimized = true;
    target
        .settable_attributes
        .extend([AxAttribute::Main, AxAttribute::Minimized]);
    let window = target.window_id;
    client.add_window(front);
    client.add_window(target);
    let session = MacOsAxSession::new(client.clone());

    assert!(
        matches!(session.focus(window).expect("focus"), OperationResult::Partial { observed: Some(tessera_backend::FocusOutcome::NoOp { window: observed }), .. } if observed == window)
    );
    assert_eq!(
        client.write_history(),
        [
            AxWriteAction::SetMinimized {
                window,
                minimized: false,
            },
            AxWriteAction::SetFocused { window },
        ]
    );
}
#[test]
fn refusing_focus_without_ax_main_is_not_reported_as_applied() {
    use tessera_backend::facets::WindowFocusRequest;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    client.set_activation_refused(true);
    let mut front = ax_window(409);
    front.pid = Some(1);
    front.focused = true;
    front.focused_in_app = true;
    let mut target = ax_window(410);
    target.pid = Some(2);
    target.minimized = true;
    target.settable_attributes.insert(AxAttribute::Minimized);
    let id = target.window_id;
    client.add_window(front);
    client.add_window(target);
    let session = MacOsAxSession::new(client.clone());

    assert!(matches!(
        session.focus(id),
        Ok(OperationResult::Partial { .. })
    ));
    let target = client.window(id).unwrap();
    assert!(!target.minimized);
    assert!(!target.focused);
    assert!(client.window(WindowId::new(409)).unwrap().focused);
}
#[test]
fn stale_window_focus_does_not_confirm_another_window_is_focused() {
    use tessera_backend::facets::WindowFocusRequest;
    let client = Arc::new(MockAxClient::new());
    client.set_activation_refused(true);
    let mut front = ax_window(411);
    front.focused = true;
    front.focused_in_app = true;
    let mut target = ax_window(412);
    target.focused_in_app = true;
    let id = target.window_id;
    client.add_window(front);
    client.add_window(target);
    let session = MacOsAxSession::new(client.clone());
    assert!(matches!(
        session.focus(id),
        Ok(OperationResult::Partial { .. })
    ));
    assert!(client.window(WindowId::new(411)).unwrap().focused);
}
#[test]
fn unreadable_focused_window_identity_is_not_reported_as_applied() {
    use tessera_backend::facets::WindowFocusRequest;
    let client = Arc::new(MockAxClient::new());
    let target = ax_window(413);
    let id = target.window_id;
    client.add_window(target);
    client.set_focus_identity_failing(true);
    let session = MacOsAxSession::new(client);
    assert!(matches!(
        session.focus(id),
        Ok(OperationResult::Partial { .. })
    ));
}
#[test]
fn already_focused_without_ax_main_needs_no_write() {
    use tessera_backend::facets::WindowFocusRequest;
    let client = Arc::new(MockAxClient::new());
    let mut target = ax_window(420);
    target.focused = true;
    target.focused_in_app = true;
    let id = target.window_id;
    client.add_window(target);
    let session = MacOsAxSession::new(client.clone());
    assert!(matches!(
        session.focus(id),
        Ok(OperationResult::Applied {
            observed: tessera_backend::FocusOutcome::NoOp { .. },
            ..
        })
    ));
    assert_eq!(client.write_count(), 0);
}

#[test]
fn already_focused_does_not_need_ax_main_query() {
    use tessera_backend::facets::WindowFocusRequest;
    let client = Arc::new(MockAxClient::new());
    let mut target = ax_window(421);
    target.focused = true;
    target.focused_in_app = true;
    let id = target.window_id;
    client.add_window(target);
    client.set_main_query_failing(true);
    let session = MacOsAxSession::new(client.clone());
    assert!(matches!(
        session.focus(id),
        Ok(OperationResult::Applied {
            observed: tessera_backend::FocusOutcome::NoOp { .. },
            ..
        })
    ));
    assert_eq!(client.write_count(), 0);
}

#[test]
fn another_window_of_the_same_app_can_take_focus_without_ax_main() {
    use tessera_backend::facets::WindowFocusRequest;
    let client = Arc::new(MockAxClient::new());
    let mut front = ax_window(422);
    front.focused = true;
    front.focused_in_app = true;
    let mut target = ax_window(423);
    target.focused_in_app = true;
    let id = target.window_id;
    client.add_window(front);
    client.add_window(target);
    let session = MacOsAxSession::new(client.clone());
    assert!(matches!(
        session.focus(id),
        Ok(OperationResult::Applied {
            observed: tessera_backend::FocusOutcome::Executed { .. },
            ..
        })
    ));
    assert!(client.window(id).unwrap().focused);
}

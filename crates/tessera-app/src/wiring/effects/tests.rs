// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::session_helpers::*;

/// A denied or unconfirmed operation is worded by the catalog, not by
/// backend prose: the HUD text follows the language.
#[test]
fn a_refused_or_unconfirmed_effect_renders_in_the_reader_language() {
    let localizer = tessera_i18n::Localizer::with_locale("pt-BR");
    let denied: Result<OperationResult<()>, BackendError> = Ok(OperationResult::Denied {
        reason: tessera_backend::DiagnosticCode::RequestFailed,
    });
    let pending: Result<OperationResult<()>, BackendError> =
        Ok(OperationResult::PendingConfirmation {
            operation_id: tessera_backend::OperationId(1),
            deadline: std::time::Instant::now(),
        });
    for (result, wording) in [
        (denied, "não foi possível entregar a solicitação"),
        (pending, "não foi confirmada antes do prazo"),
    ] {
        let failure = applied_or_unsupported(result, BackendOperation::WindowFocusRequest)
            .expect_err("not applied");
        let text = failure.into_app_error().render(&localizer);
        assert!(text.contains(wording), "{text}");
        assert!(!text.contains("the operation"), "{text}");
    }
}

/// A shortcut that toggles a saved setting still applies when the file
/// cannot be written, and says so instead of dropping the failure.
#[test]
fn a_shortcut_toggle_reports_a_failed_save() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let config_dir = dir.path().join("tessera");
    std::fs::create_dir_all(&config_dir).unwrap();
    let path = config_dir.join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = isolated_session(path.clone());
    let backup_dir = dir.path().join("tessera-backup");
    std::fs::rename(&config_dir, &backup_dir).unwrap();
    std::fs::write(&config_dir, b"blocked").unwrap();
    let expected = session.localizer().text(message_ids::CONFIG_SAVE_OPEN);

    for (command, count) in [
        (Command::ToggleTiling, 1),
        (Command::ToggleNewWindowsToMain, 0),
    ] {
        let handled = session.handle(crate::wiring::Input::Command(command.clone()));
        let feedback = handled.feedback;
        assert!(handled.result.is_ok(), "{command:?}");
        assert_eq!(
            feedback
                .iter()
                .filter(|message| message.text.starts_with(&expected))
                .count(),
            count,
            "{command:?} should report once per failure streak: {feedback:?}"
        );
    }
    assert!(
        !session.state().policy.tiling_enabled,
        "the toggle still applies"
    );

    std::fs::remove_file(&config_dir).unwrap();
    std::fs::rename(&backup_dir, &config_dir).unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "tiling-enabled: true\n"
    );
}

/// The shortcut persists the toggle, as the Mouse page does.
#[test]
fn the_focus_follows_mouse_shortcut_persists_the_value() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = isolated_session(path.clone());
    assert!(
        !session
            .store
            .config
            .preferences()
            .unwrap()
            .focus_follows_mouse
    );
    assert_eq!(session.execute(Command::ToggleFocusFollowsMouse), Ok(()));
    assert!(session.state().policy.focus_follows_mouse);
    assert!(
        session
            .store
            .config
            .preferences()
            .unwrap()
            .focus_follows_mouse
    );
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("focus-follows-mouse"), "{saved}");
}

/// The shortcut's toggle with the Mouse page open: the value the effect saved tells the open
/// page to read the session again — once — so the control and its confirmed value follow
/// without an edit of the page's own (an edit through the page would flip the value without
/// raising the flag).
#[test]
fn the_focus_follows_mouse_shortcut_tells_an_open_page_to_read_the_session_again() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = isolated_session(path.clone());
    assert_eq!(session.execute(Command::ToggleFocusFollowsMouse), Ok(()));

    // Told once: the poller turns this into one session-changed action, not a reload.
    assert!(
        session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Values),
        "the open page was not told to read the session again"
    );
    assert!(
        !session
            .take_preferences_changes()
            .contains(tessera_ui::SessionChange::Values),
        "the page was told to read the session again twice"
    );
}

/// The shortcut says the new state on the HUD, since the Mouse page may be closed.
#[test]
fn the_focus_follows_mouse_shortcut_announces_the_new_state_on_the_hud() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = isolated_session(path);
    session.drain_feedback();
    for enabled in [true, false] {
        assert_eq!(session.execute(Command::ToggleFocusFollowsMouse), Ok(()));
        let expected = HudNotice::new(
            HudMessage::FocusFollowsMouseChanged(enabled),
            &session.localizer,
        );
        assert!(session.drain_feedback().contains(&expected));
    }
}

#[derive(Clone, Default)]
struct CapturedLog(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for CapturedLog {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn pending_confirmation_is_logged_with_window_and_requested_frame() {
    settle_tracing();
    let buffer = CapturedLog::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    let localizer = tessera_i18n::Localizer::with_locale("en");
    tracing::subscriber::with_default(subscriber, || {
        log_pending_confirmation(
            &localizer,
            WindowId::new(7),
            Rect::new(1, 2, 300, 400).unwrap(),
        );
    });
    let logs = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("window=7"), "{logs}");
    assert!(logs.contains("requested=300x400+1+2"), "{logs}");
    assert!(logs.contains("awaiting confirmation"), "{logs}");
}

#[test]
fn reconcile_emits_structured_divergence_correction_and_give_up_diagnostics() {
    settle_tracing();
    let win = WindowId::new(101);
    let requested_frame = Rect::new(0, 0, 800, 600).unwrap();
    let observed_frame = Rect::new(10, 10, 200, 200).unwrap();

    let buffer = CapturedLog::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();

    let localizer = tessera_i18n::Localizer::with_locale("en");
    let mut conciliation = FrameConciliation::default();

    let snapshot = tessera_backend::Snapshot {
        screen: Rect::new(0, 0, 1920, 1080).unwrap(),
        active_window: None,
        windows: vec![tessera_backend::WindowInfo {
            window: win,
            frame: observed_frame,
            client: observed_frame,
            extents: None,
            state: tessera_backend_test_support::ordinary(),
            membership: tessera_core::WorkspaceId::new(0).into(),
            output: None,
        }],
        workspace: tessera_core::WorkspaceId::new(0),
        workspaces: vec![tessera_core::WorkspaceId::new(0)],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: vec!["1".into()],
        workspace_keys: Vec::new(),
        outputs: Vec::new(),
    };

    conciliation.capture(&snapshot);
    let plan = vec![tessera_core::layout::Placement {
        window: win,
        frame: requested_frame,
    }];
    conciliation.plan_frames(OutputId::new(0), plan.clone(), None);
    conciliation.conciliator.plan_frames(&plan);

    let start_time = std::time::Instant::now();
    let held = std::collections::HashSet::new();

    tracing::subscriber::with_default(subscriber, || {
        // Initial reconciliation detects divergence and emits correction.
        let decision = conciliation.reconcile(&held, start_time);
        frame_conciliation::trace::log_reconciliation(&localizer, conciliation.reconciliation());
        for corr in &decision.corrections {
            frame_conciliation::trace::log_correction(&localizer, corr);
        }

        let logs_tick1 = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
        assert!(
            logs_tick1.contains("window=101"),
            "tick 1 log must contain window id 101, got:\n{logs_tick1}"
        );
        assert!(
            logs_tick1.contains("observed=200x200+10+10"),
            "tick 1 log must contain observed geometry, got:\n{logs_tick1}"
        );
        assert!(
            logs_tick1.contains("correction=\"request-frame\"")
                || logs_tick1.contains("correction=request-frame"),
            "tick 1 log must contain correction sent, got:\n{logs_tick1}"
        );

        // Retry after 600ms.
        let t2 = start_time + std::time::Duration::from_millis(600);
        let _ = conciliation.reconcile(&held, t2);

        // Retry and give up after 1200ms.
        let t3 = start_time + std::time::Duration::from_millis(1200);
        let _ = conciliation.reconcile(&held, t3);
        for give_up in &conciliation.reconciliation().give_up {
            frame_conciliation::trace::log_give_up(&localizer, &give_up.divergence);
        }

        let logs_all = String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap();
        assert!(
            logs_all.contains("conciliation gave up on window order")
                || logs_all.contains("kind=frame-mismatch"),
            "give-up diagnostic event must be logged, got:\n{logs_all}"
        );
        assert!(
            logs_all.contains("attempts=2") || logs_all.contains("attempts=1"),
            "log must contain attempts, got:\n{logs_all}"
        );
    });
}

/// A class that sanitizes to nothing falls through to the instance; when
/// both are empty or hostile there is no name and the HUD shows the window
/// code instead.
#[test]
fn window_app_falls_back_from_a_hostile_class_to_the_instance() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    let mut session = isolated_session(path);
    let named = |id, class: &str, instance: &str| {
        let mut window = tessera_core::Window::new(
            WindowId::new(id),
            tessera_core::OutputId::new(0),
            tessera_core::WorkspaceId::new(0),
        );
        window.observed.identity.class = class.into();
        window.observed.identity.instance = instance.into();
        window
    };
    session.state.windows = [
        named(1, "\u{202e}\n", "foot"),
        named(2, "\u{202e}\n", "\u{200b}"),
        named(3, "", ""),
        named(4, "Kitty", "foot"),
    ]
    .into_iter()
    .map(|w| (w.id(), w))
    .collect();

    assert_eq!(
        session.window_app(WindowId::new(1)).as_deref(),
        Some("foot")
    );
    assert_eq!(session.window_app(WindowId::new(2)), None);
    assert_eq!(session.window_app(WindowId::new(3)), None);
    assert_eq!(
        session.window_app(WindowId::new(4)).as_deref(),
        Some("Kitty")
    );
    assert_eq!(session.window_app(WindowId::new(99)), None);
    let fallback = session
        .window_app(WindowId::new(2))
        .unwrap_or_else(|| window_code(WindowId::new(2)));
    assert_eq!(fallback, window_code(WindowId::new(2)));
}

#[test]
fn presentation_mode_silences_all_hud_feedback() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\nenables-layout-hud: true\n").unwrap();
    let mut session = isolated_session(path);
    session.drain_feedback();

    assert_eq!(session.execute(Command::TogglePresentationMode), Ok(()));
    assert!(session.state().presentation_mode);
    session.drain_feedback();

    assert_eq!(session.execute(Command::ToggleFocusFollowsMouse), Ok(()));
    assert!(session.drain_feedback().is_empty());

    session.push_feedback(HudNotice::new(
        HudMessage::WindowNotPlaced { app: "Notes" },
        &session.localizer,
    ));
    assert!(session.drain_feedback().is_empty());
}

#[test]
fn scratchpad_hide_and_show_repeat_without_clobbering_tiled_plan() {
    let dir = tempfile::tempdir().expect("temporary config tree");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    let mut session = isolated_session(path);

    let output = OutputId::new(1);
    let w1 = WindowId::new(1);
    let w2 = WindowId::new(2);
    let work_area = Rect::new(0, 0, 1920, 1080).unwrap();
    session.state.outputs.push(tessera_core::observed::Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        id: output,
        key: tessera_core::OutputKey::new("DP-1"),
        name: "DP-1".into(),
        connector: None,
        frame: Some(work_area),
        reported_work_area: Some(work_area),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(tessera_core::geometry::RationalScale::default()),
        rotation: None,
        primary: true,
        builtin: false,
    });
    for w in [w1, w2] {
        tessera_core::apply_command(
            &mut session.state,
            Command::AddWindow(Box::new(tessera_core::observed::Window::new(
                w,
                output,
                tessera_core::WorkspaceId::new(0),
            ))),
        )
        .unwrap();
    }
    session.state.record_focus(Some(w1)).unwrap();

    assert_eq!(session.execute(Command::AssignScratchpad), Ok(()));
    assert_eq!(session.execute(Command::ToggleScratchpad), Ok(()));
    assert!(!session.state().scratchpad_visible);
    assert!(
        session
            .frames
            .conciliator
            .orders_view(session.clock.now())
            .iter()
            .any(|v| v.window == w1 && v.order == tessera_core::conciliation::Order::Iconify)
    );

    // Show scratchpad: withdraws Iconify, keeps w2 in tiled plan without clobbering it.
    assert_eq!(session.execute(Command::ToggleScratchpad), Ok(()));
    assert!(session.state().scratchpad_visible);
    let plan = session.frames.frame_plan(&session.state);
    assert!(plan.iter().any(|p| p.window == w2));
    assert!(!plan.iter().any(|p| p.window == w1));
    assert!(
        !session
            .frames
            .conciliator
            .orders_view(session.clock.now())
            .iter()
            .any(|v| v.window == w1 && v.order == tessera_core::conciliation::Order::Iconify)
    );

    // Second hide cycle must still issue Iconify (not suppressed by window_limit_iconified).
    assert_eq!(session.execute(Command::ToggleScratchpad), Ok(()));
    assert!(!session.state().scratchpad_visible);
    assert!(
        session
            .frames
            .conciliator
            .orders_view(session.clock.now())
            .iter()
            .any(|v| v.window == w1 && v.order == tessera_core::conciliation::Order::Iconify)
    );
}

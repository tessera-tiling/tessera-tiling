// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn transient_window_inherits_parent_workspace_during_observation() {
    let mut inventory = snapshot();
    // Window 1 is on workspace 2.
    inventory.windows[0].membership = tessera_core::WorkspaceId::new(2).into();
    // Window 2 is reported on workspace 0 by the backend, but is transient for window 1.
    inventory.windows[1].membership = tessera_core::WorkspaceId::new(0).into();

    let mut fx = fixture_with(CONFIG, Some(inventory));
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(2),
        tessera_backend::facets::WindowMetadata {
            pid: None,
            own_process: tessera_core::observed::Observed::Known(false),
            instance: "child".into(),
            class: "Dialog".into(),
            app_names: Vec::new(),
            title: "Child Dialog".into(),
            parent: tessera_core::observed::ParentRelation::Parent(WindowId::new(1)),
            window_types: vec![tessera_backend::facets::WindowType::Dialog],
            accepts_input: Some(true),
            minimum_size: None,
            maximum_size: None,
        },
    );
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowMetadataChanged(WindowId::new(2)));
    fx.session.handle(Input::Tick).result.unwrap();
    let state = fx.session.state();

    let w1 = state.window(WindowId::new(1)).expect("window 1 exists");
    let w2 = state.window(WindowId::new(2)).expect("window 2 exists");

    assert_eq!(
        w1.observed.membership,
        tessera_core::observed::WindowMembership::One(tessera_core::model::WorkspaceId::new(2))
    );
    assert_eq!(
        w2.observed.membership,
        tessera_core::observed::WindowMembership::One(tessera_core::model::WorkspaceId::new(2)),
        "transient window inherits parent workspace"
    );
}

#[test]
fn ignore_menu_bar_preference_ignores_dock_struts_and_uses_full_output_frame() {
    let inventory = snapshot();
    let fx_default = fixture_with(
        "layouts: [column]\nignore-menu-bar: false\n",
        Some(inventory.clone()),
    );
    let output0 = tessera_core::model::OutputId::new(0);
    assert!(
        fx_default
            .session
            .state()
            .output_work_area(output0)
            .is_some()
    );

    let fx_ignore = fixture_with(
        "layouts: [column]\nignore-menu-bar: true\n",
        Some(inventory),
    );
    assert_eq!(
        fx_ignore.session.state().output_work_area(output0),
        Some(rect(0, 0, 1000, 800))
    );
}

#[test]
fn toggle_tiling_and_new_windows_to_main_persist_across_reload() {
    let mut fx = fixture("layouts: [tall]\ntiling-enabled: true\nnew-windows-to-main: false\n");
    assert!(fx.session.state().policy.tiling_enabled);
    assert!(!fx.session.state().policy.new_windows_to_main);

    // Toggle tiling off and new-windows-to-main on
    fx.handle(tessera_app::wiring::Input::Command(Command::ToggleTiling))
        .map(drop)
        .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleNewWindowsToMain,
    ))
    .map(drop)
    .unwrap();
    assert!(!fx.session.state().policy.tiling_enabled);
    assert!(fx.session.state().policy.new_windows_to_main);

    // Reload configuration (SIGHUP)
    fx.session.handle(Input::Reload).result.unwrap();
    assert!(
        !fx.session.state().policy.tiling_enabled,
        "tiling_enabled survives reload"
    );
    assert!(
        fx.session.state().policy.new_windows_to_main,
        "new_windows_to_main survives reload"
    );
}

/// A backend that cannot place windows (macOS without Accessibility) keeps the
/// header off across a reload: the file's `tiling-enabled: true` is a wish, not
/// what the session does.
#[test]
fn reloading_a_session_that_cannot_place_windows_keeps_tiling_off() {
    // The registry takes a `'static` factory; this test is its only user.
    static FACTORY: std::sync::LazyLock<NoPlacement> =
        std::sync::LazyLock::new(|| NoPlacement(Factory(Arc::new(Shared::default()))));
    let shared = Arc::clone(&(FACTORY.0).0);
    let factory: &'static NoPlacement = &FACTORY;
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        "tiling-enabled: true\nlayouts:\n  - tall\n",
        None,
        shared,
        factory,
        "en",
    );
    assert!(!fx.session.missing_tiling_operations().is_empty());
    let header = |fx: &Fixture| tessera_app::wiring::preferences_model(&fx.session).tiling_enabled;
    assert!(!header(&fx), "the session opened in diagnostic mode");

    fx.session.handle(Input::Reload).result.unwrap();
    assert!(!header(&fx), "a reload does not turn tiling on");
}

/// Re-opening the backend (`reopen_backend`, after a permission change) over a session
/// that still cannot place windows keeps tiling off: the file's `tiling-enabled: true`
/// is not what the session does, as on a reload.
#[test]
fn reopening_a_backend_that_cannot_place_windows_keeps_tiling_off() {
    // The registry takes a `'static` factory; this test is its only user.
    static FACTORY: std::sync::LazyLock<NoPlacement> =
        std::sync::LazyLock::new(|| NoPlacement(Factory(Arc::new(Shared::default()))));
    let shared = Arc::clone(&(FACTORY.0).0);
    let factory: &'static NoPlacement = &FACTORY;
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        "tiling-enabled: true\nlayouts:\n  - tall\n",
        None,
        Arc::clone(&shared),
        factory,
        "en",
    );
    let header = |fx: &Fixture| tessera_app::wiring::preferences_model(&fx.session).tiling_enabled;
    assert!(!header(&fx), "the session opened in diagnostic mode");

    shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SessionInvalidated {
            epoch: tessera_core::SessionEpoch::initial(),
            reason: tessera_backend::SessionInvalidation::PermissionGranted,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(!fx.session.missing_tiling_operations().is_empty());
    assert!(
        !fx.session.state().policy.tiling_enabled,
        "the re-opened session tiles nothing"
    );
    assert!(!header(&fx), "a re-opened backend does not turn tiling on");
}

/// Turning tiling on where windows cannot be placed (macOS without
/// Accessibility) is refused with the typed missing-operation reason, from the
/// tray, the shortcut actions and Preferences alike: the header stays off, the
/// file keeps `tiling-enabled: false`, and nothing asks for geometry
/// (the header state is the session's, not the preferences').
#[test]
fn turning_tiling_on_in_a_session_that_cannot_place_windows_is_refused() {
    // The registry takes a `'static` factory; this test is its only user.
    static FACTORY: std::sync::LazyLock<NoPlacement> =
        std::sync::LazyLock::new(|| NoPlacement(Factory(Arc::new(Shared::default()))));
    let shared = Arc::clone(&(FACTORY.0).0);
    let factory: &'static NoPlacement = &FACTORY;
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        "tiling-enabled: false\nwindow-max-count: 1\nlayouts:\n  - tall\n",
        None,
        shared,
        factory,
        "pt-BR",
    );
    assert!(!fx.session.missing_tiling_operations().is_empty());
    FACTORY.0.0.take();

    let pt = tessera_i18n::Localizer::with_locale("pt-BR");
    let notice = pt.text("error-app-tiling-needs-permission");
    for input in [
        Input::Tray(tessera_ui::tray::TrayAction::ToggleTiling),
        Input::Action("toggle-tiling".into()),
        Input::Action("enable-tiling".into()),
        Input::Preferences(PreferencesChange::SetTilingEnabled(true)),
    ] {
        let label = format!("{input:?}");
        // The tray and the actions tell the user the one sentence naming the
        // permission; Preferences says it in its footer instead.
        let tells_user = !matches!(input, Input::Preferences(_));
        let handled = fx.session.handle(input);
        assert_eq!(
            handled.feedback.iter().any(|n| n.text == notice),
            tells_user,
            "{label}: {:?}",
            handled.feedback
        );
        assert!(
            handled.feedback.iter().all(|n| !n.text.contains("backend")),
            "{label}: {:?}",
            handled.feedback
        );
        let error = handled.result.unwrap_err();
        assert_eq!(
            error.message_id(),
            message_ids::BACKEND_MISSING_OPERATION,
            "{label}"
        );
        assert!(
            !tessera_app::wiring::preferences_model(&fx.session).tiling_enabled,
            "{label}: the header stays off"
        );
        // The reason is the catalog's sentence for the typed reason, never the
        // backend's English description, and it says a permission is missing
        // (the same catalog sentence).
        assert!(error.needs_permission(), "{label}");
        let rendered = error.render(&pt);
        for id in [
            message_ids::BACKEND_MISSING_OPERATION,
            message_ids::UNSUPPORTED_PERMISSION_REQUIRED,
        ] {
            assert!(rendered.contains(&pt.text(id)), "{label}: {rendered}");
        }
        assert!(!rendered.contains("window_move"), "{label}: {rendered}");
    }
    let on_disk = std::fs::read_to_string(&fx.config).unwrap();
    assert!(on_disk.contains("tiling-enabled: false"), "{on_disk}");
    let placements: Vec<String> = FACTORY
        .0
        .0
        .take()
        .into_iter()
        .filter(|line| line.starts_with("geometry:") || line.starts_with("minimize:"))
        .collect();
    assert_eq!(placements, Vec::<String>::new());

    // Turning it off stays a plain no-op success.
    fx.session
        .handle(Input::Action("disable-tiling".into()))
        .result
        .unwrap();

    // The preferences window reads one sentence that names the permission,
    // not the diagnostic wording above.
    let session = std::rc::Rc::new(std::cell::RefCell::new(fx.session));
    let on_change = tessera_app::wiring::preferences_on_change(
        session,
        std::rc::Rc::default(),
        std::rc::Rc::new(std::cell::RefCell::new(
            tessera_ui::notification::Notifier::with_strategies(
                tessera_settings::NotificationStyle::Hud,
                std::rc::Rc::new(Silent),
                std::rc::Rc::new(Silent),
            ),
        )),
        std::rc::Rc::new(std::cell::Cell::new("pt-BR")),
        tessera_i18n::LocaleEnv::default(),
    );
    let failure = on_change(PreferencesChange::SetTilingEnabled(true)).unwrap_err();
    let pt = tessera_i18n::Localizer::with_locale("pt-BR");
    assert!(
        matches!(failure, tessera_ui::ChangeFailure::NeedsPermission(_)),
        "{failure:?}"
    );
    assert_eq!(
        failure.rejection(),
        Some(pt.text("error-app-tiling-needs-permission").as_str())
    );
    assert!(!failure.message().contains("backend"), "{failure:?}");
}

/// Diagnostic mode projects the file's `tiling-enabled: true` with tiling off:
/// neither startup nor a reload asks the backend to place or minimize a window.
#[test]
fn a_session_that_cannot_place_windows_requests_no_frames_from_the_configuration() {
    // The registry takes a `'static` factory; this test is its only user.
    static FACTORY: std::sync::LazyLock<NoPlacement> =
        std::sync::LazyLock::new(|| NoPlacement(Factory(Arc::new(Shared::default()))));
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    // One slot for three windows: tiling on would place one and minimize two.
    std::fs::write(
        &config,
        "tiling-enabled: true\nwindow-max-count: 1\nlayouts:\n  - tall\n",
    )
    .unwrap();
    let registry = tessera_backend::BackendRegistry::new().register(&*FACTORY);
    let (mut session, _) = App::load_with_registry(config, "en", &registry).unwrap();
    assert!(!session.missing_tiling_operations().is_empty());
    let placements = |log: Vec<String>| {
        log.into_iter()
            .filter(|line| line.starts_with("geometry:") || line.starts_with("minimize:"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        placements(FACTORY.0.0.take()),
        Vec::<String>::new(),
        "startup"
    );

    session.handle(Input::Reload).result.unwrap();
    assert_eq!(
        placements(FACTORY.0.0.take()),
        Vec::<String>::new(),
        "reload"
    );
}

#[test]
fn reloading_the_configuration_keeps_the_session_alive() {
    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\nfocus-follows-mouse: true\nnew-windows-to-main: true\n",
    );
    assert_eq!(
        fx.session.state().effective(None).layout(),
        tessera_core::layout::LayoutId::Tall
    );
    assert!(fx.session.state().policy.focus_follows_mouse);
    assert!(fx.session.state().policy.new_windows_to_main);
    assert!(
        fx.session
            .config()
            .preferences()
            .unwrap()
            .focus_follows_mouse
    );

    std::fs::write(
        &fx.config,
        "layouts:\n  - wide\n  - tall\nwindow-max-count: 2\nfocus-follows-mouse: false\nnew-windows-to-main: false\n",
    )
    .unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    assert_eq!(
        fx.session.state().effective(None).layout(),
        tessera_core::layout::LayoutId::Wide
    );
    assert_eq!(fx.session.state().policy.window_max_count, 2);
    assert!(!fx.session.state().policy.focus_follows_mouse);
    assert!(!fx.session.state().policy.new_windows_to_main);
    assert!(
        !fx.session
            .config()
            .preferences()
            .unwrap()
            .focus_follows_mouse
    );
    assert!(!fx.shared.take().is_empty(), "windows are retiled");

    // A broken file is reported and changes nothing.
    std::fs::write(&fx.config, "layouts: [unterminated").unwrap();
    let error = fx.session.handle(Input::Reload).result.unwrap_err();
    assert_eq!(error.message_id(), tessera_i18n::ids::ERROR_CONFIG_PARSE);
    assert_eq!(
        fx.session.state().effective(None).layout(),
        tessera_core::layout::LayoutId::Wide
    );
    assert_eq!(fx.session.state().policy.window_max_count, 2);
    assert_eq!(fx.session.config().window_max_count, 2);
    assert!(!fx.session.state().policy.focus_follows_mouse);
    assert!(!fx.session.state().policy.new_windows_to_main);
    fx.session
        .handle(Input::Action("display-current-layout".into()))
        .result
        .unwrap();
}

#[test]
fn both_startup_modes_share_one_path_and_differ_only_in_first_activation() {
    let none: [&str; 0] = [];
    let (CliMode::Gui(menu), CliMode::Gui(autostart)) = (
        parse_args(none).unwrap().mode,
        parse_args(["--autostart"]).unwrap().mode,
    ) else {
        panic!("both launches must be GUI starts");
    };

    assert_eq!(menu, StartupMode::Preferences);
    assert_eq!(autostart, StartupMode::Controller);
    assert!(menu.presents_preferences_on_start());
    assert!(!autostart.presents_preferences_on_start());
}

// unix-only: SIGHUP is a Unix signal; Windows has console control events.
#[cfg(unix)]
#[test]
fn sighup_becomes_a_reload_intent_instead_of_terminating_the_process() {
    use tessera_app::platform::SignalSource;
    use tessera_app::runtime::daemon::SignalIntent;

    // The signal thread calls the wake handler once it queued the intent, so
    // the test waits for that call instead of polling the queue.
    let (woke, wakes) = std::sync::mpsc::channel();
    let signals = SignalSource::install_waking(move || {
        let _ = woke.send(());
    })
    .unwrap();
    signal_hook::low_level::raise(signal_hook::consts::SIGHUP).unwrap();

    wakes
        .recv_timeout(Duration::from_secs(20))
        .expect("the signal thread never queued the intent");
    assert_eq!(
        signals.pending().collect::<Vec<_>>(),
        vec![SignalIntent::Reload]
    );
}

// linux-only: sd_notify datagrams exist only on Linux (macOS: recv WouldBlock)
#[cfg(target_os = "linux")]
#[test]
fn ready_notification_reaches_the_service_manager_socket() {
    use std::os::unix::net::UnixDatagram;

    // `NOTIFY_SOCKET` is process-global, so the notification is sent from a
    // child process that inherits it; the parent never mutates its own env.
    let dir = tempfile::tempdir().unwrap();
    let socket_path = dir.path().join("notify");
    let socket = UnixDatagram::bind(&socket_path).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();

    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "commands_dispatch::startup_reload::notify_child",
            "--ignored",
            "--nocapture",
        ])
        .env("NOTIFY_SOCKET", &socket_path)
        .status()
        .unwrap();
    assert!(status.success());

    let mut buffer = [0_u8; 64];
    let length = socket.recv(&mut buffer).unwrap();
    assert_eq!(&buffer[..length], b"READY=1\n");
}

/// Body of the child process spawned by the test above.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "child process helper; invoked by ready_notification_reaches_the_service_manager_socket"]
fn notify_child() {
    tessera_app::runtime::daemon::DaemonNotifier::default()
        .ready()
        .unwrap();
}

// --- Overflow: a window that refuses to shrink below its real minimum ---

/// The core window id used by the overflow tests.
const OVERFLOW_WINDOW: WindowId = WindowId::new(1);

/// A clamped outcome: the manager refused the requested width and kept the
/// window at its real minimum instead.
fn clamped_outcome(window: WindowId, requested: Rect, effective: Rect) -> BackendEvent {
    common::clamped(window.raw(), requested, effective)
}

/// An inventory whose second output is too narrow for the clamped window.
///
/// The default policy moves a window that does not fit to the output that has
/// room, and floats it when no output has room. This inventory is the second
/// case: nothing else can host a 638 pixel wide window.
fn narrow_second_output_snapshot() -> Snapshot {
    let mut inventory = snapshot();
    inventory.outputs[1].frame = Some(rect(1000, 0, 600, 800));
    inventory.windows[2].frame = rect(1000, 0, 600, 800);
    inventory.windows[2].client = rect(1000, 0, 600, 800);
    inventory
}

#[test]
fn clamped_geometry_is_learned_and_retiles_once() {
    let mut fx = fixture_with(CONFIG, Some(narrow_second_output_snapshot()));

    // The manager clamped the request: 628 asked, 638 granted.
    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));

    fx.session.handle(Input::Tick).result.unwrap();

    let learned = fx
        .session
        .state()
        .learned_minimum(OVERFLOW_WINDOW)
        .expect("the clamped minimum is learned");
    assert_eq!(learned.width, 638);
    // Only the width was refused: the manager granted the requested height,
    // so the height stays unknown instead of freezing the window's current
    // height as a minimum.
    assert_eq!(learned.height, 0);

    // Exactly one retile: the refusal asks for one, and never for another.
    assert_eq!(
        fx.session.overflow_retiles(),
        1,
        "one retile after the refusal: {:?}",
        fx.shared.take()
    );
}

#[test]
fn applied_geometry_does_not_retile() {
    let mut fx = fixture(CONFIG);

    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            OVERFLOW_WINDOW,
            rect(0, 0, 500, 800),
            rect(0, 0, 500, 800),
            GeometryStatus::Applied,
        )));

    fx.session.handle(Input::Tick).result.unwrap();

    // Nothing was refused, so nothing is learned and nothing is retiled.
    assert!(
        fx.session
            .state()
            .learned_minimum(OVERFLOW_WINDOW)
            .is_none(),
        "an applied frame teaches nothing"
    );
    assert_eq!(fx.session.overflow_retiles(), 0);
    assert!(
        fx.shared.take().is_empty(),
        "an applied frame never schedules a retile"
    );
}

#[test]
fn a_second_clamp_for_the_same_window_does_not_retile_twice() {
    let mut fx = fixture_with(CONFIG, Some(narrow_second_output_snapshot()));

    // Both refusals reach the session before the first retile is applied:
    // the frames it requests are answered in the same tick, and an applied
    // frame would retire the pending retile.
    for _ in 0..2 {
        fx.push_event(clamped_outcome(
            OVERFLOW_WINDOW,
            rect(0, 0, 628, 800),
            rect(0, 0, 638, 800),
        ));
    }
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(
        fx.session.overflow_retiles(),
        1,
        "at most one retile per refusal: {:?}",
        fx.shared.take()
    );
}

#[test]
fn an_applied_frame_retires_pending_retile_and_ignores_superseded_refusal() {
    let mut fx = fixture_with(CONFIG, Some(narrow_second_output_snapshot()));

    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.overflow_retiles(), 1);

    // The applied 638 frame retires the pending retile. The later 628 refusal is
    // an answer to an older order and must not trigger overflow again.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            OVERFLOW_WINDOW,
            rect(0, 0, 638, 800),
            rect(0, 0, 638, 800),
            GeometryStatus::Applied,
        )));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.overflow_retiles(), 1);

    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(
        fx.session.overflow_retiles(),
        1,
        "the superseded 628 refusal must not trigger another retile"
    );
}

#[test]
fn the_default_policy_grows_the_window_into_its_own_column_first() {
    let mut fx = fixture(CONFIG);

    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();

    // The window stays on its output: the column grows to the learned
    // minimum and the neighbours give up the space.
    assert_eq!(fx.session.overflow_retiles(), 1);

    let log = fx.shared.take();
    assert!(
        !requested_frames(&log)
            .iter()
            .any(|&(window, x, ..)| window == OVERFLOW_WINDOW.raw() && x == 1000),
        "the window is not moved to the second output: {log:?}"
    );
}

#[test]
fn the_default_policy_moves_a_window_that_does_not_fit_to_the_output_with_room() {
    // The first output cannot hold the window even at its minimum size, so
    // the window has to leave it.
    let mut inventory = snapshot();
    inventory.outputs[0].frame = Some(rect(0, 0, 400, 800));
    inventory.windows[0].frame = rect(0, 0, 400, 800);
    inventory.windows[0].client = rect(0, 0, 400, 800);
    inventory.windows[1].frame = rect(0, 0, 400, 800);
    inventory.windows[1].client = rect(0, 0, 400, 800);
    let mut fx = fixture_with(CONFIG, Some(inventory));

    // The manager leaves the window at the minimum it clamped it to: the frame
    // the move takes to the other output is that one, which the manager
    // applies there (a narrower one would prove the minimum wrong).
    if let Some(inventory) = fx.shared.inventory.lock().unwrap().as_mut() {
        inventory.windows[0].frame = rect(0, 0, 638, 800);
        inventory.windows[0].client = rect(0, 0, 638, 800);
    }
    let output = fx.session.state().window(OVERFLOW_WINDOW).unwrap().output();
    let requested = fx
        .session
        .state()
        .placements_for_output(output)
        .unwrap()
        .into_iter()
        .find(|placement| placement.window == OVERFLOW_WINDOW)
        .unwrap()
        .frame;
    let effective = rect(requested.x(), requested.y(), 638, requested.height());
    fx.push_event(clamped_outcome(OVERFLOW_WINDOW, requested, effective));
    fx.session.handle(Input::Tick).result.unwrap();

    // The window left the output it was on and joined the one with room, so
    // both outputs are re-tiled.
    assert_eq!(fx.session.overflow_retiles(), 2);

    let log = fx.shared.take();
    assert!(
        requested_frames(&log)
            .iter()
            .any(|&(window, x, ..)| window == OVERFLOW_WINDOW.raw() && x == 1000),
        "the window is placed on the second output: {log:?}"
    );
}

#[test]
fn the_float_policy_takes_the_window_that_does_not_fit_out_of_the_tiling() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");

    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(fx.session.overflow_retiles(), 1);
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "the window floats on its output"
    );

    // The floating state survives the next observation.
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "the floating state is authoritative"
    );
    // A larger work area makes learned floor fit again.
    let mut inventory = snapshot();
    inventory.outputs[0].frame = Some(rect(0, 0, 2000, 800));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        !fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "the overflow-floated window returns to tiling when area grows"
    );
}
/// The window manager refused a slot and taught no minimum: that much space is never offered
/// again, whatever asks for the layout pass, and a larger slot is.
#[test]
fn a_refused_slot_is_not_tried_twice_and_a_larger_one_is() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");
    refuse(&fx, rect(0, 0, 500, 800));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(overflow_window_floats(&fx), "the refused window floats");
    fx.shared.take();

    fx.push_event(BackendEvent::WindowFrameChanged {
        window: OVERFLOW_WINDOW,
        frame: rect(10, 0, 500, 800),
    });
    fx.session.handle(Input::Tick).result.unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ReevaluateWindows,
    ))
    .unwrap();
    fx.session.handle(Input::Tick).result.unwrap();

    assert!(overflow_window_floats(&fx), "the same space is not tried");
    assert_eq!(fx.session.overflow_retiles(), 1);
    let asked = requested_frames(&fx.shared.take());
    assert!(
        asked.iter().all(|(id, ..)| *id != OVERFLOW_WINDOW.raw()),
        "{asked:?}"
    );

    let mut inventory = snapshot();
    inventory.outputs[0].frame = Some(rect(0, 0, 1100, 800));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(!overflow_window_floats(&fx), "550 is larger than 500");
}

/// A declared minimum that the refused slot already held explains nothing, so it does not
/// bring the window back to that slot.
#[test]
fn a_window_with_a_minimum_that_refuses_a_large_enough_slot_does_not_flap() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");
    fx.shared.metadata.lock().unwrap().insert(
        OVERFLOW_WINDOW,
        tessera_backend::facets::WindowMetadata {
            minimum_size: Some(tessera_backend::MinimumClientSize {
                width: 100,
                height: 100,
            }),
            ..Default::default()
        },
    );
    fx.session.handle(Input::Tick).result.unwrap();
    refuse(&fx, rect(0, 0, 500, 800));
    for _ in 0..3 {
        fx.session.handle(Input::Tick).result.unwrap();
        fx.handle(tessera_app::wiring::Input::Command(
            Command::ReevaluateWindows,
        ))
        .unwrap();
        assert!(overflow_window_floats(&fx));
    }
}

/// A custom layout may give less than the native one, which the readmission reads: the native
/// slot of the day of the refusal is the space that is not offered twice.
#[test]
fn a_window_refused_under_a_custom_layout_does_not_flap() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");
    let answers = tessera_app_test_support::LayoutAnswers::default();
    fx.session.install_custom_layouts(Box::new(
        tessera_app_test_support::FakeCustomLayouts::with_scripts(&[("spiral", "x")])
            .answered_by(&answers),
    ));
    fx.handle(Input::Action("select-custom-spiral".into()))
        .unwrap();
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_some()
    );
    let given = rect(0, 0, 300, 800);
    let output = fx.session.state().window(OVERFLOW_WINDOW).unwrap().output();
    let placement = tessera_core::layout::Placement {
        window: OVERFLOW_WINDOW,
        frame: given,
    };
    let outcome = tessera_app::EvaluationOutcome {
        placements: vec![placement],
        state: None,
    };
    answers
        .lock()
        .unwrap()
        .push((output, tessera_app::LayoutResult::Done(outcome)));
    fx.handle(Input::Tick).unwrap();
    refuse(&fx, given);
    for _ in 0..3 {
        fx.session.handle(Input::Tick).result.unwrap();
        fx.handle(tessera_app::wiring::Input::Command(
            Command::ReevaluateWindows,
        ))
        .unwrap();
        assert!(overflow_window_floats(&fx));
    }
}

/// The manager refuses `requested` for its origin, which teaches no minimum size.
fn refuse(fx: &Fixture, requested: Rect) {
    fx.push_event(BackendEvent::GeometryReconciled(GeometryOutcome::new(
        OVERFLOW_WINDOW,
        requested,
        rect(10, 0, requested.width(), requested.height()),
        GeometryStatus::Rejected,
    )));
}

fn overflow_window_floats(fx: &Fixture) -> bool {
    let window = fx.session.state().window(OVERFLOW_WINDOW).unwrap();
    window.is_floating()
}

#[test]
fn an_overflow_floated_window_returns_when_a_neighbor_disappears() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");

    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating()
    );

    let mut inventory = snapshot();
    inventory.windows.retain(|w| w.window != WindowId::new(2));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowDisappeared(WindowId::new(2)));
    fx.session.handle(Input::Tick).result.unwrap();

    assert!(
        !fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "overflow-floated window returns to tiling when neighbor disappears"
    );
}

#[test]
fn an_overflow_floated_window_returns_when_layout_changes() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");

    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating()
    );

    // Switching to Wide gives each stacked row the full 1000 px width (>= 638).
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    fx.session.handle(Input::Tick).result.unwrap();

    assert!(
        !fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "overflow-floated window returns to tiling when new layout has room"
    );
}

#[test]
fn an_overflow_floated_window_returns_when_neighbor_is_manually_floated() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");

    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating()
    );

    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetWindowFloating {
            window: WindowId::new(2),
            floating: true,
        },
    ))
    .map(drop)
    .unwrap();
    fx.session.handle(Input::Tick).result.unwrap();

    assert!(
        !fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "overflow-floated window returns to tiling when neighbor is manually floated"
    );
    assert!(
        fx.session
            .state()
            .window(WindowId::new(2))
            .unwrap()
            .is_floating(),
        "manually floated neighbor stays floating"
    );
}

#[test]
fn an_overflow_floated_window_returns_when_learned_minimum_drops() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");

    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating()
    );

    // A later Applied geometry narrower than the old floor lowers learned_minimum
    // below the 500 px tall slot, allowing readmission.
    fx.push_event(BackendEvent::GeometryReconciled(GeometryOutcome::new(
        OVERFLOW_WINDOW,
        rect(0, 0, 480, 800),
        rect(0, 0, 480, 800),
        GeometryStatus::Applied,
    )));
    fx.session.handle(Input::Tick).result.unwrap();

    assert!(
        !fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "overflow-floated window returns to tiling when learned minimum drops"
    );
}

#[test]
fn a_manually_floated_window_stays_floating_when_area_grows_or_neighbor_closes() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\noverflow-policy: float\n");

    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetWindowFloating {
            window: OVERFLOW_WINDOW,
            floating: true,
        },
    ))
    .map(drop)
    .unwrap();
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating()
    );

    let mut inventory = snapshot();
    inventory.outputs[0].frame = Some(rect(0, 0, 2000, 800));
    inventory.windows.retain(|w| w.window != WindowId::new(2));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::OutputsChanged);
    fx.push_event(BackendEvent::WindowDisappeared(WindowId::new(2)));
    fx.session.handle(Input::Tick).result.unwrap();

    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "manually floated window must stay floating even when area grows and neighbor closes"
    );
}

#[test]
fn a_repeated_wm_refusal_after_readmission_re_floats_without_looping() {
    let mut fx = fixture_with(
        "layouts:\n  - tall\n  - wide\noverflow-policy: float\n",
        Some(snapshot()),
    );

    *fx.shared.apply_frames.lock().unwrap() = true;
    let clock = fx.manual_clock();
    let settle = |fx: &mut Fixture| {
        for _ in 0..6 {
            clock.advance(std::time::Duration::from_millis(500));
            fx.session.handle(Input::Tick).result.unwrap();
        }
    };
    fx.shared
        .min_widths
        .lock()
        .unwrap()
        .insert(OVERFLOW_WINDOW, 638);
    fx.session.handle(Input::Start).result.unwrap();
    fx.handle(Input::Command(Command::SetMainPaneRatio(0.4)))
        .unwrap();
    settle(&mut fx);
    assert_eq!(
        fx.session.state().minimum_floor(OVERFLOW_WINDOW).width,
        638,
        "client requests: {:?}",
        fx.shared.take()
    );
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating()
    );
    assert_eq!(fx.session.overflow_retiles(), 1);

    // Neighbor disappears -> window is readmitted to tiling.
    fx.shared
        .min_widths
        .lock()
        .unwrap()
        .insert(OVERFLOW_WINDOW, 1200);
    let mut inventory = snapshot();
    inventory.windows.retain(|w| w.window != WindowId::new(2));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowDisappeared(WindowId::new(2)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        !fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating()
    );

    // The WM confirms the larger limit after readmission. An opening reply alone cannot float it.
    settle(&mut fx);
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "WM refusal after readmission must re-float the window"
    );
    assert_eq!(fx.session.overflow_retiles(), 2);

    // Subsequent ticks with unrelated frame events do not loop float <-> tile.
    for _ in 0..3 {
        fx.push_event(BackendEvent::WindowFrameChanged {
            window: OVERFLOW_WINDOW,
            frame: rect(0, 0, 1200, 800),
        });
        fx.session.handle(Input::Tick).result.unwrap();
    }
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "repeated refusal must not enter a float-tile loop"
    );
    assert_eq!(fx.session.overflow_retiles(), 2);
}

#[test]
fn the_hud_announces_the_policy_only_when_the_option_is_on() {
    let mut fx = fixture_with(
        "layouts:\n  - tall\n  - wide\nlayout-suggestions: false\n",
        Some(narrow_second_output_snapshot()),
    );
    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.handle(Input::Tick).unwrap();
    assert!(
        fx.take_feedback().is_empty(),
        "the warning is off by default"
    );

    let mut fx = fixture_with(
        "layouts:\n  - tall\n  - wide\noverflow-hud-warning: true\nlayout-suggestions: false\n",
        Some(narrow_second_output_snapshot()),
    );
    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 628, 800),
        rect(0, 0, 638, 800),
    ));
    fx.handle(Input::Tick).unwrap();

    let feedback = fx.take_feedback();
    assert_eq!(feedback.len(), 1, "{feedback:?}");
    assert!(
        feedback[0].contains(
            &tessera_i18n::Localizer::with_locale("en").text("ui-overflow-policy-shrink-neighbors")
        ),
        "the policy is named: {feedback:?}"
    );
}

#[test]
fn a_learned_floor_wider_than_the_area_leaves_the_tiling_instead_of_overlapping() {
    // The `column` layout gives every window its own column, so the learned
    // floor of one window is the floor of its column.
    let mut fx = fixture("layouts:\n  - column\n  - tall\noverflow-policy: float\n");
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Column,
    )))
    .map(drop)
    .unwrap();

    // The manager refused to make the window narrower than 1200 pixels, which
    // is wider than the 1000 pixel work area of the output.
    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 500, 800),
        rect(0, 0, 1200, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();

    let learned = fx
        .session
        .state()
        .learned_minimum(OVERFLOW_WINDOW)
        .expect("the clamped minimum is learned");
    assert_eq!(learned.width, 1200);

    // The window leaves the tiling: the layout would otherwise overlap it
    // with its neighbour, and an overlap is never an option.
    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "the window that cannot fit floats"
    );
}

#[test]
fn the_shrink_neighbors_policy_keeps_the_window_tiled_when_the_floors_fit() {
    let mut fx = fixture("layouts:\n  - column\n  - tall\noverflow-policy: shrink-neighbors\n");
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Column,
    )))
    .map(drop)
    .unwrap();

    // The floor fits the area next to the other window, so the neighbour
    // gives up the space and the window stays tiled.
    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 500, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();

    assert!(
        !fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "the window keeps its place in the tiling"
    );
    assert!(
        fx.session
            .state()
            .learned_minimum(OVERFLOW_WINDOW)
            .is_some(),
        "the floor is learned either way"
    );
}

#[test]
fn a_layout_that_no_longer_fits_the_learned_floors_applies_the_policy() {
    let mut fx = fixture("layouts:\n  - column\n  - tall\noverflow-policy: shrink-neighbors\n");
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    fx.push_event(clamped_outcome(
        OVERFLOW_WINDOW,
        rect(0, 0, 500, 800),
        rect(0, 0, 638, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        !fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating()
    );

    // The output shrinks, so the learned floor no longer fits the area. The
    // layout cannot place the windows without overlapping them, so the policy
    // decides what happens to the window that does not fit.
    let mut inventory = snapshot();
    inventory.outputs[0].frame = Some(rect(0, 0, 500, 800));
    inventory.windows[0].frame = rect(0, 0, 250, 800);
    inventory.windows[0].client = rect(0, 0, 250, 800);
    inventory.windows[1].frame = rect(250, 0, 250, 800);
    inventory.windows[1].client = rect(250, 0, 250, 800);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);

    fx.session.handle(Input::Tick).result.unwrap();

    assert!(
        fx.session
            .state()
            .window(OVERFLOW_WINDOW)
            .unwrap()
            .is_floating(),
        "the window that no longer fits leaves the tiling"
    );
}

#[test]
fn window_dropped_drag_swap_respects_learned_minimums_without_overlap() {
    let mut fx = fixture("layouts:\n  - column\n  - tall\noverflow-policy: shrink-neighbors\n");
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Column,
    )))
    .map(drop)
    .unwrap();

    // Window 1 learns a minimum width of 600 px (out of 1000 px on SCREEN_A).
    fx.push_event(clamped_outcome(
        WindowId::new(1),
        rect(0, 0, 500, 800),
        rect(0, 0, 600, 800),
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take();

    // Drag window 1 over window 2 (at x=500..1000, pointer at 700).
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDropped {
            window: WindowId::new(1),
            target: tessera_backend::DropTarget::Position { x: 700, y: 400 },
        });
    fx.session.handle(Input::Tick).result.unwrap();

    let frames: Vec<(u64, Rect)> = common::requested_frames(&fx.shared.take())
        .into_iter()
        .map(|(id, x, y, w, h)| (id, rect(x, y, w, h)))
        .collect();

    let mut latest = std::collections::HashMap::new();
    for (id, r) in frames {
        latest.insert(id, r);
    }

    let f1 = latest.get(&1).copied().expect("window 1 has geometry");
    let f2 = latest.get(&2).copied().expect("window 2 has geometry");

    // Window 1 must still have at least its learned minimum 600 px width.
    assert!(
        f1.width() >= 600,
        "window 1 width must be >= 600, got {}",
        f1.width()
    );

    // Window 1 and 2 must not overlap!
    let overlap = f1.x() < f2.x() + f2.width() as i32
        && f2.x() < f1.x() + f1.width() as i32
        && f1.y() < f2.y() + f2.height() as i32
        && f2.y() < f1.y() + f1.height() as i32;
    assert!(
        !overlap,
        "frames must not overlap after drag swap: w1={f1:?}, w2={f2:?}"
    );
}

#[test]
fn failed_save_keeps_value_and_reports_error() {
    let mut fx = fixture("layouts:\n  - tall\nfocus-follows-mouse: false\n");
    // The config path is a directory, so the save fails for every uid:
    // permission bits alone do not stop root (`CAP_DAC_OVERRIDE`).
    std::fs::remove_file(&fx.config).unwrap();
    std::fs::create_dir(&fx.config).unwrap();

    let result = fx.handle(Input::Action("toggle-focus-follows-mouse".into()));

    assert_eq!(result, Ok(Reply::Applied));
    assert!(
        fx.session.state().policy.focus_follows_mouse,
        "failed save must keep toggled value in memory"
    );
    let feedback = fx.take_feedback();
    let expected = tessera_i18n::Localizer::with_locale("en")
        .text("error-app-config-save-open")
        .split('{')
        .next()
        .unwrap()
        .trim()
        .to_owned();
    assert!(
        feedback.iter().any(|msg| msg.contains(&expected)),
        "failed save must report error to HUD feedback: {feedback:?}"
    );
}

#[test]
fn config_reload_replaces_policy_whole() {
    let mut fx = fixture("layouts:\n  - tall\nfocus-follows-mouse: false\nwindow-max-count: 0\n");
    let before = std::sync::Arc::clone(&fx.session.state().policy);
    assert!(!before.focus_follows_mouse);
    assert_eq!(before.window_max_count, 0);

    std::fs::write(
        &fx.config,
        "layouts:\n  - wide\nfocus-follows-mouse: true\nwindow-max-count: 3\n",
    )
    .unwrap();
    fx.session.handle(Input::Reload).result.unwrap();

    let after = std::sync::Arc::clone(&fx.session.state().policy);
    assert!(!std::sync::Arc::ptr_eq(&before, &after));
    assert!(after.focus_follows_mouse);
    assert_eq!(after.window_max_count, 3);
    assert_eq!(
        after.configured_layouts(),
        &[tessera_core::layout::LayoutId::Wide]
    );
}

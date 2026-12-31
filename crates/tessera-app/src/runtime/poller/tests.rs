// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::session_helpers::RecordingAdapter;
use crate::wiring::session_helpers::session_with_config;

/// The actions the provider ran when the running session reloaded `file`.
fn actions_run_by_a_reload_of(file: &str, offers: bool) -> Vec<String> {
    let (dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    std::fs::write(dir.path().join("tessera.yml"), file).unwrap();
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        if offers {
            vec![tessera_ui::PREFERENCES_RELOADED_ACTION]
        } else {
            Vec::new()
        },
    ));

    apply_reload(
        &session,
        Some(&application),
        &DaemonNotifier::with_notify(|_| Ok(())),
        &ReadinessGate::new(),
        &Localizer::with_locale("en"),
        &tessera_i18n::LocaleEnv::default(),
    );

    ran.take()
}

/// The open preferences window shows the configuration it was built from: a
/// reload that replaced it must reach the window (macOS: margin 24 stayed on
/// the Spacing page while the file said 31).
#[test]
fn an_applied_reload_tells_the_provider_to_rebuild_its_preferences_window() {
    assert_eq!(
        actions_run_by_a_reload_of("layouts:\n  - wide\n", true),
        [tessera_ui::PREFERENCES_RELOADED_ACTION]
    );
}

#[test]
fn a_refused_reload_leaves_the_preferences_window_alone() {
    assert!(actions_run_by_a_reload_of("layouts: [\n", true).is_empty());
}

#[test]
fn a_provider_without_the_action_is_not_asked_for_it() {
    assert!(actions_run_by_a_reload_of("layouts:\n  - wide\n", false).is_empty());
}

/// A window that opened on its own reaches the provider as the session-changed action, not
/// as a rebuild, and only once.
#[test]
fn a_window_changed_by_itself_runs_the_session_changed_action_not_the_reload() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![
            tessera_ui::PREFERENCES_RELOADED_ACTION,
            tessera_ui::SESSION_CHANGED_ACTION,
        ],
    ));
    session
        .borrow_mut()
        .record_preferences_change(tessera_ui::SessionChange::Windows);

    follow_session_changes(&session, &application);
    follow_session_changes(&session, &application);

    assert_eq!(ran.take(), [tessera_ui::SESSION_CHANGED_ACTION]);
}

/// The shortcut's toggle (`SetFocusFollowsMouse`, saved by its effect) reaches an open Mouse
/// page as the session-changed action, not as a rebuild: the page object — its control and
/// confirmed value, and its confirm/revert state — survives and reads the session again,
/// with no edit flowing back through the page.
#[test]
fn the_shortcut_toggle_runs_the_session_changed_action_not_the_reload() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![
            tessera_ui::PREFERENCES_RELOADED_ACTION,
            tessera_ui::SESSION_CHANGED_ACTION,
        ],
    ));
    session
        .borrow_mut()
        .record_preferences_change(tessera_ui::SessionChange::Values);

    follow_session_changes(&session, &application);
    follow_session_changes(&session, &application);

    assert_eq!(ran.take(), [tessera_ui::SESSION_CHANGED_ACTION]);
}

/// A provider that only reloads its open window (WinUI 3, iced) still hears a monitor that
/// changed its size: the reload is the one way it reads the session again.
#[test]
fn a_resolution_change_reloads_a_window_without_the_session_changed_action() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![tessera_ui::PREFERENCES_RELOADED_ACTION],
    ));
    session
        .borrow_mut()
        .record_preferences_change(tessera_ui::SessionChange::Geometry);

    assert!(follow_session_changes(&session, &application));
    assert!(!follow_session_changes(&session, &application));

    assert_eq!(ran.take(), [tessera_ui::PREFERENCES_RELOADED_ACTION]);
}

/// A monitor plugged in during the same tick as a window that opened on its own rebuilds the
/// window once; the rebuilt window reads the fresh session, so no re-read follows.
#[test]
fn a_monitor_and_a_window_in_one_tick_run_only_the_reload() {
    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![
            tessera_ui::PREFERENCES_RELOADED_ACTION,
            tessera_ui::SESSION_CHANGED_ACTION,
        ],
    ));
    {
        let mut session = session.borrow_mut();
        session.record_preferences_change(tessera_ui::SessionChange::Windows);
        session.record_preferences_change(tessera_ui::SessionChange::Outputs);
    }

    assert!(follow_session_changes(&session, &application));
    assert!(!follow_session_changes(&session, &application));

    assert_eq!(ran.take(), [tessera_ui::PREFERENCES_RELOADED_ACTION]);
}

/// Trace the real observation boundary into the provider action. This proves the shared
/// output-change route, not that KDE startup used it for the reported second reload.
#[test]
fn an_output_observation_traces_one_provider_reload_action() {
    let (_dir, mut session) = session_with_config("");
    let mut snapshot = session.backend().snapshot().expect("fake inventory");
    let output = |name: &str| tessera_backend::OutputInfo {
        identity: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        output: tessera_backend::OutputId::new(1),
        name: name.to_owned(),
        connector: None,
        frame: Some(tessera_core::geometry::Rect::new(0, 0, 800, 600).unwrap()),
        primary: true,
        connected: true,
    };
    snapshot.outputs = vec![output("first monitor")];
    session.observe_backend_snapshot(snapshot.clone()).unwrap();
    session.take_preferences_changes();
    let before = crate::wiring::preferences_model(&session).monitors;

    snapshot.outputs = vec![output("late monitor")];
    session.observe_backend_snapshot(snapshot).unwrap();
    let after = crate::wiring::preferences_model(&session).monitors;
    let session = RefCell::new(session);
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![
            tessera_ui::PREFERENCES_RELOADED_ACTION,
            tessera_ui::SESSION_CHANGED_ACTION,
        ],
    ));

    assert_ne!(
        before, after,
        "the observed output label changes the UI model"
    );
    assert!(follow_session_changes(&session, &application));
    assert!(!follow_session_changes(&session, &application));
    assert_eq!(ran.take(), [tessera_ui::PREFERENCES_RELOADED_ACTION]);
}

/// What the provider ran when the tray asked to confirm "Reset layouts".
fn actions_run_by_a_confirm(also: Option<&'static str>) -> Vec<String> {
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        also.into_iter().collect(),
    ));
    confirm_reset_layouts(&application);
    ran.take()
}

/// GTK and Qt register no prompt action: the tray opens About, whose button
/// asks the same question.
#[test]
fn confirm_reset_layouts_without_the_prompt_action_opens_about() {
    assert_eq!(actions_run_by_a_confirm(None), [PREFERENCES_ACTION]);
}

/// macOS and Windows register the prompt: it runs and About stays closed.
#[test]
fn confirm_reset_layouts_with_the_prompt_action_does_not_open_about() {
    assert_eq!(
        actions_run_by_a_confirm(Some(tessera_ui::RESET_LAYOUTS_ACTION)),
        [tessera_ui::RESET_LAYOUTS_ACTION]
    );
}

/// "Preferences…" of the tray leaves the reader on the page that is open, as a second start does.
#[cfg(unix)]
#[test]
fn preferences_in_the_tray_asks_for_no_page() {
    use crate::wiring::Input;
    use tessera_ui::tray::TrayAction;

    let (dir, mut session) = session_with_config("");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = crate::platform::ControlPort::start_in(dir.path(), waker);
    let ran = Rc::new(RefCell::new(Vec::new()));
    let pages = SectionId::all().iter().map(|section| {
        let action = preferences_page_action(*section).into_boxed_str();
        &*Box::leak(action)
    });
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        pages.collect(),
    ));

    let answer = session.handle(Input::Tray(TrayAction::OpenPreferences));
    let Ok(Reply::OpenPage(page)) = answer.result else {
        panic!("the tray opens Preferences, not {:?}", answer.result);
    };
    show_page(&port, &application, page);

    assert_eq!(ran.take(), [PREFERENCES_ACTION]);
}

/// The window runs in a process of its own: while it is connected it hears the page of the tray
/// entry, and the daemon starts nothing; once none is connected, the provider opens the page.
#[cfg(unix)]
#[test]
fn a_tray_page_reaches_the_window_that_is_open() {
    use crate::platform::control::connect_preferences_session;
    use tessera_ui::preferences::remote::Push;

    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = crate::platform::ControlPort::start_in(dir.path(), waker);
    let service = PreferencesService::new(
        Rc::new(|| tessera_ui::PreferencesModel::new(&Localizer::with_locale("en"))),
        Rc::new(|_| Ok(())),
    );
    let ran = Rc::new(RefCell::new(Vec::new()));
    let page_action = preferences_page_action(SectionId::Shortcuts);
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![Box::leak(page_action.clone().into_boxed_str())],
    ));

    show_page(&port, &application, Some(SectionId::Shortcuts));
    assert_eq!(ran.take(), [page_action]);

    let runtime = dir.path().to_path_buf();
    let (tell, told) = std::sync::mpsc::channel();
    let (shown, asked) = std::sync::mpsc::channel();
    let window = std::thread::spawn(move || {
        let mut session = connect_preferences_session(&runtime).expect("connects");
        session.subscribe().expect("subscribes");
        tell.send(Vec::new()).expect("the test listens");
        asked.recv().expect("the page was asked");
        // The answer to a request comes after everything that was pushed before it.
        session.subscribe().expect("subscribes again");
        tell.send(session.poll().expect("the link holds"))
            .expect("the test listens");
    });
    let next_from_the_window = || loop {
        port.run_preferences(&service);
        match told.recv_timeout(std::time::Duration::from_millis(2)) {
            Ok(heard) => break heard,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(error) => panic!("the window ended: {error}"),
        }
    };
    assert!(next_from_the_window().is_empty(), "it subscribed");
    show_page(&port, &application, Some(SectionId::Layouts));
    shown.send(()).expect("the window listens");
    assert_eq!(
        next_from_the_window(),
        [SectionId::Shortcuts, SectionId::Layouts].map(|page| Push::Activate(Some(page))),
        "the page asked while it started, then the one asked now"
    );
    window.join().expect("the window thread");
    assert!(ran.take().is_empty(), "the daemon opens nothing itself");
}

#[cfg(unix)]
#[test]
fn tray_integration_selects_one_window_in_both_arrival_orders() {
    use crate::platform::control::connect_preferences_session;
    use tessera_ui::preferences::remote::Push;

    let dir = tempfile::tempdir().unwrap();
    let (waker, _wakes) = crate::platform::wake_channel().unwrap();
    let port = crate::platform::ControlPort::start_in(dir.path(), waker);
    let service = PreferencesService::new(
        Rc::new(|| tessera_ui::PreferencesModel::new(&Localizer::with_locale("en"))),
        Rc::new(|_| Ok(())),
    );
    let ran = Rc::new(RefCell::new(Vec::new()));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter::offering(
        &ran,
        vec![tessera_ui::ASK_INTEGRATION_INSTALL_ACTION],
    ));

    show_integration_install(&port, &application);
    assert_eq!(ran.take(), [tessera_ui::ASK_INTEGRATION_INSTALL_ACTION]);

    let runtime = dir.path().to_path_buf();
    let (tell, told) = std::sync::mpsc::channel();
    let (go, wait) = std::sync::mpsc::channel();
    let window = std::thread::spawn(move || {
        let mut session = connect_preferences_session(&runtime).unwrap();
        session.subscribe().unwrap();
        tell.send(session.poll().unwrap()).unwrap();
        wait.recv().unwrap();
        session.subscribe().unwrap();
        tell.send(session.poll().unwrap()).unwrap();
    });
    let receive = || loop {
        port.run_preferences(&service);
        match told.recv_timeout(std::time::Duration::from_millis(2)) {
            Ok(heard) => break heard,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(error) => panic!("window ended: {error}"),
        }
    };
    assert!(
        receive().is_empty(),
        "a later remote window gets no duplicate question"
    );
    show_integration_install(&port, &application);
    go.send(()).unwrap();
    assert_eq!(receive(), [Push::ActivateIntegrationInstall]);
    assert!(
        ran.take().is_empty(),
        "a connected remote window takes the request"
    );
    window.join().unwrap();
}

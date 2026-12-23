// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::wiring::session_helpers::*;

/// The startup names its UI provider, and why it fell back, in every
/// shipped locale.
#[test]
fn the_ui_provider_messages_are_localized_in_every_locale() {
    let fallback = UiFallback {
        forced: Some("qt".to_owned()),
        reasons: vec![(
            UiProviderId::ADWAITA,
            tessera_ui::UiUnavailableReason::Provider {
                provider: UiProviderId::ADWAITA,
                reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_CANNOT_LOAD,
                args: vec![
                    ("path", "libadwaita-1.so.0".to_owned()),
                    ("error", "no such file".to_owned()),
                ],
            },
        )],
        ..UiFallback::default()
    };
    let silent = UiFallback {
        forced: None,
        reasons: Vec::new(),
        ..UiFallback::default()
    };
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let (in_use, none) = ui_provider_messages(&localizer, UiProviderId::GTK, None);

        assert!(in_use.contains("gtk"), "{locale}: {in_use}");
        assert!(
            !in_use.contains(message_ids::UI_PROVIDER.as_str()),
            "{locale}"
        );
        assert_eq!(none, None, "{locale}: the first choice is no hand-over");

        let (_, fallen) = ui_provider_messages(&localizer, UiProviderId::GTK, Some(&fallback));
        let fallen = fallen.expect("a hand-over is reported");
        for part in ["TESSERA_UI=qt", "gtk", "adwaita: ", "libadwaita-1.so.0"] {
            assert!(fallen.contains(part), "{locale}: {part} in {fallen}");
        }
        assert!(!fallen.contains("debug-info-"), "{locale}: {fallen}");

        let (_, fallen) = ui_provider_messages(&localizer, UiProviderId::GTK, Some(&silent));
        let fallen = fallen.expect("reported");
        assert!(!fallen.contains("TESSERA_UI"), "{locale}: {fallen}");
        assert!(!fallen.contains("none"), "{locale}: {fallen}");
    }
    assert_ne!(
        ui_provider_messages(&Localizer::with_locale("en"), UiProviderId::GTK, None).0,
        ui_provider_messages(&Localizer::with_locale("pt-BR"), UiProviderId::GTK, None).0,
    );
}

/// A UI runtime that keeps the callback of `every`, so a test runs one tick
/// of the poll loop by hand.
///
/// Pattern: none; a test double for the runtime duty traits.
///
/// The loop's `every` callback: one poll loop tick.
type Tick = Box<dyn FnMut() -> bool>;
type ManualTickCallback = Option<Tick>;

#[derive(Clone, Default)]
struct ManualLoop(
    Rc<RefCell<ManualTickCallback>>,
    /// Why each tick finds a failure of the shell, if it does.
    Rc<std::cell::Cell<Option<&'static str>>>,
);

impl ManualLoop {
    fn tick(&self) -> bool {
        let mut tick = self.0.borrow_mut().take().expect("the loop is installed");
        let again = tick();
        *self.0.borrow_mut() = Some(tick);
        again
    }
}

impl tessera_ui::AppLifecycle for ManualLoop {
    fn application_id(&self) -> Option<String> {
        None
    }
    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        Ok(())
    }
    fn is_remote(&self) -> bool {
        false
    }
    fn activate(&self) {}
    fn connect_activate(&self, _callback: Rc<dyn Fn()>) {}
    fn hold(&self) -> Box<dyn tessera_ui::UiApplicationHold> {
        unimplemented!("the loop never holds the application")
    }
    fn run(&self, _args: &[&str]) -> u8 {
        0
    }
    fn quit(&self) {}
    fn take_failures(&self) -> Vec<tessera_ui::UiRuntimeFailure> {
        let failure = |reason: &str| tessera_ui::UiRuntimeFailure {
            message_id: tessera_i18n::ids::ERROR_UI_CLIPBOARD_FAILED,
            reason: reason.to_owned(),
        };
        self.1.get().map(failure).into_iter().collect()
    }
}

impl tessera_ui::ActionBus for ManualLoop {
    fn activate_action(&self, _name: &str) {}
    fn add_action(&self, _name: &str, _callback: Rc<dyn Fn()>) {}
    fn has_action(&self, _name: &str) -> bool {
        false
    }
}

impl tessera_ui::PreferencesHost for ManualLoop {
    fn configure_preferences(
        &self,
        _model: tessera_ui::PreferencesModel,
        _snapshot: Rc<dyn Fn() -> tessera_ui::PreferencesModel>,
        _open_windows: Rc<dyn Fn() -> tessera_ui::preferences::OpenWindows>,
        _click_picker: Option<Rc<dyn tessera_ui::preferences::WindowPicker>>,
        _on_change: Rc<dyn Fn(tessera_ui::PreferencesChange) -> Result<(), ChangeFailure>>,
    ) {
    }
}

impl tessera_ui::Timers for ManualLoop {
    fn every(&self, _interval: std::time::Duration, callback: Box<dyn FnMut() -> bool>) {
        *self.0.borrow_mut() = Some(callback);
    }
    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        Err(tessera_ui::UiRuntimeError::Unsupported)
    }
    fn once_after(&self, _delay: std::time::Duration, _callback: Box<dyn FnOnce()>) {}
}

impl tessera_ui::HudHost for ManualLoop {
    fn create_hud(
        &self,
        _timeout: std::time::Duration,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn tessera_ui::HudSurface> {
        unimplemented!("the loop never shows the HUD")
    }
}

impl tessera_ui::TrayHost for ManualLoop {
    fn create_tray(
        &self,
        _icon: tessera_ui::tray::TrayIcon,
        _tree: &tessera_ui::toolkit::component::Tree,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _on_action: tessera_ui::tray::TrayActionCallback,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        Err(tessera_ui::tray::TrayError::Unsupported("manual loop"))
    }
    fn create_notifier(
        &self,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn tessera_ui::NotificationStrategy> {
        struct Press(tessera_ui::tray::TrayActionCallback);
        impl tessera_ui::NotificationStrategy for Press {
            fn try_deliver(
                &self,
                _: &str,
                notice: &tessera_ui::hud::HudNotice,
            ) -> Result<(), tessera_ui::NotificationError> {
                if let Some((first, _)) = &notice.actions {
                    (self.0)(first.action.clone());
                }
                Ok(())
            }
        }
        Rc::new(Press(callback))
    }
}

/// Shows nothing: the feedback of a tick is not what this test proves.
struct Silent;

impl tessera_ui::NotificationStrategy for Silent {
    fn try_deliver(
        &self,
        _: &str,
        _: &tessera_ui::hud::HudNotice,
    ) -> Result<(), tessera_ui::NotificationError> {
        Ok(())
    }
}

fn silent_notifier() -> Notifier {
    Notifier::with_strategies(NotificationStyle::Hud, Rc::new(Silent), Rc::new(Silent))
}

/// What the poll loop of `application` needs over `session`, with no tray, wake or feedback.
fn poll_context(
    application: ApplicationHandle,
    session: Rc<RefCell<App>>,
    app_notifier: Rc<RefCell<Notifier>>,
) -> poller::PollContext {
    let (_requests, tray_requests) = std::sync::mpsc::channel();
    poller::PollContext {
        session,
        app_notifier,
        hud: Rc::default(),
        application,
        relaunch_flag: Rc::new(std::cell::Cell::new(false)),
        terminal_backend_error: Rc::new(RefCell::new(None)),
        active_locale: Rc::new(std::cell::Cell::new("en")),
        signals: SignalSource::install().expect("signal source"),
        notifier: DaemonNotifier::with_notify(|_| Ok(())),
        readiness: Rc::new(poller::ReadinessGate::new()),
        tray_requests,
        mcp_waker: Err(crate::runtime::wakeup::WakeUnavailable::Missing),
        control: crate::platform::ControlPort::start(Err(
            crate::runtime::wakeup::WakeUnavailable::Missing,
        )),
        wakes: None,
        mirror_tray: Box::new(|_, _| {}),
        reconcile_tray: Box::new(|| {}),
        startup_feedback: Vec::new(),
        supervised: false,
    }
}

/// Installs the poll loop over `session` on `runtime`.
fn install_loop(
    runtime: &ManualLoop,
    session: Rc<RefCell<App>>,
    app_notifier: Rc<RefCell<Notifier>>,
    hud: Rc<RefCell<Option<Hud>>>,
    notifier: DaemonNotifier,
    readiness: Rc<poller::ReadinessGate>,
) {
    poller::install(poller::PollContext {
        hud,
        notifier,
        readiness,
        ..poll_context(
            ApplicationHandle::from_runtime(runtime.clone()),
            session,
            app_notifier,
        )
    });
}

/// Keeps the text of each notice it shows.
#[derive(Clone, Default)]
struct Heard(Rc<RefCell<Vec<String>>>);

impl tessera_ui::NotificationStrategy for Heard {
    fn try_deliver(
        &self,
        _: &str,
        notice: &tessera_ui::hud::HudNotice,
    ) -> Result<(), tessera_ui::NotificationError> {
        self.0.borrow_mut().push(notice.text.clone());
        Ok(())
    }
}

/// The controller stops after ten failed ticks. Alone it stays and tells the user on the card;
/// under a service manager it tells the system and ends with a failure.
#[rstest::rstest]
fn ten_failures_end_the_loop_only_under_a_service_manager(#[values(false, true)] supervised: bool) {
    static SCRIPT: Script = Script::new();
    static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));
    SCRIPT
        .events_fail
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let dir = tempfile::tempdir().expect("temporary config tree");
    let session = scripted_session(dir.path().join("tessera.yml"), &FACTORY);
    let (system, card) = (Heard::default(), Heard::default());
    let notifier = Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::new(system.clone()),
        Rc::new(card.clone()),
    );
    let runtime = ManualLoop::default();
    let context = poller::PollContext {
        supervised,
        ..poll_context(
            ApplicationHandle::from_runtime(runtime.clone()),
            Rc::new(RefCell::new(session)),
            Rc::new(RefCell::new(notifier)),
        )
    };
    let terminal = Rc::clone(&context.terminal_backend_error);
    poller::install(context);
    for _ in 1..tessera_core::backoff::BACKEND_FAILURE_LIMIT {
        assert!(runtime.tick());
    }
    assert_eq!(runtime.tick(), !supervised);
    let told = |heard: &Heard| {
        let stopped = |text: &&String| text.contains("lost contact");
        heard.0.borrow().iter().filter(stopped).count()
    };
    assert_eq!(
        (told(&system), told(&card)),
        if supervised { (1, 0) } else { (0, 1) }
    );
    assert_eq!(
        terminal.borrow().as_ref().map(AppError::message_id),
        supervised.then_some(tessera_i18n::ids::ERROR_WINDOW_STOPPED)
    );
}

/// The first tick of a process that the user restarted says that Tessera is arranging again.
#[test]
fn the_first_tick_after_a_restart_says_it_once() {
    let (_dir, session) = session_with_config("");
    let startup_feedback = recovery_feedback(&session, true, true);
    let card = Heard::default();
    let notifier = Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::new(Silent),
        Rc::new(card.clone()),
    );
    let runtime = ManualLoop::default();
    poller::install(poller::PollContext {
        startup_feedback,
        ..poll_context(
            ApplicationHandle::from_runtime(runtime.clone()),
            Rc::new(RefCell::new(session)),
            Rc::new(RefCell::new(notifier)),
        )
    });
    assert!(runtime.tick() && runtime.tick());
    assert_eq!(*card.0.borrow(), ["Tessera is arranging again"]);
}

/// A view that fails at each drawing tells the user once, and does not hide another failure.
#[test]
fn a_shell_failure_at_each_tick_shows_one_notice() {
    let (_dir, session) = session_with_config("");
    let card = Heard::default();
    let notifier = Notifier::with_strategies(
        NotificationStyle::Hud,
        Rc::new(Silent),
        Rc::new(card.clone()),
    );
    let runtime = ManualLoop::default();
    poller::install(poll_context(
        ApplicationHandle::from_runtime(runtime.clone()),
        Rc::new(RefCell::new(session)),
        Rc::new(RefCell::new(notifier)),
    ));
    let told = |reason: &str| {
        let about = |text: &&String| text.contains(reason);
        card.0.borrow().iter().filter(about).count()
    };
    for reason in ["first-view", "second-view"] {
        runtime.1.set(Some(reason));
        assert!(runtime.tick() && runtime.tick() && runtime.tick());
        assert_eq!(told(reason), 1, "{reason}");
    }
}

/// The poll loop tells the service manager the controller is ready only
/// after a tick whose reconciliation succeeded. Failing ticks leave the
/// service unready: systemd is never told that a controller which never
/// tiled anything is healthy. Driven through `poller::install`, the code
/// that owns the declaration.
#[test]
fn the_poll_loop_declares_readiness_only_after_a_successful_reconciliation() {
    use crate::runtime::daemon::{DaemonNotifier, Notification};
    use crate::runtime::poller::ReadinessGate;
    use std::sync::atomic::Ordering::SeqCst;

    static SCRIPT: Script = Script::new();
    static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));

    let dir = tempfile::tempdir().expect("temporary config tree");
    let session = Rc::new(RefCell::new(scripted_session(
        dir.path().join("tessera/tessera.yml"),
        &FACTORY,
    )));
    let sent = Rc::new(RefCell::new(Vec::new()));
    let recorded = Rc::clone(&sent);
    let notifier = DaemonNotifier::with_notify(move |notification| {
        recorded.borrow_mut().push(notification);
        Ok(())
    });
    let readiness = Rc::new(ReadinessGate::new());
    let runtime = ManualLoop::default();
    install_loop(
        &runtime,
        session,
        Rc::new(RefCell::new(silent_notifier())),
        Rc::default(),
        notifier,
        Rc::clone(&readiness),
    );
    let ready = || {
        sent.borrow()
            .iter()
            .filter(|notification| **notification == Notification::Ready)
            .count()
    };

    SCRIPT.events_fail.store(true, SeqCst);
    for _ in 0..3 {
        assert!(runtime.tick(), "three failures do not end the loop");
    }
    assert!(!readiness.is_declared(), "no reconciliation succeeded yet");
    assert_eq!(ready(), 0, "READY=1 reached the service manager early");

    SCRIPT.events_fail.store(false, SeqCst);
    assert!(runtime.tick());
    assert!(readiness.is_declared());
    assert_eq!(ready(), 1);
    assert!(runtime.tick());
    assert_eq!(ready(), 1, "a later tick declares nothing more");
}

/// A folder sync and the reload of the control port change the configuration inside the session
/// and tell nobody: the tick is what gives the running parts the new values.
#[test]
fn a_tick_gives_the_running_parts_the_settings_now_in_force() {
    check_live_settings("hud-duration-ms: 900\nnotification-style: system\n");
}
#[test]
fn broken_configuration_correction_reaches_the_running_parts() {
    check_live_settings("window-max-count: ]");
}
fn check_live_settings(initial: &str) {
    use std::time::Duration;
    use tessera_ui::color_scheme::SchemeChoice;

    let (dir, session) = session_with_config(initial);
    let session = Rc::new(RefCell::new(session));
    let shown_for = Rc::new(std::cell::Cell::new(Duration::ZERO));
    let hud = Hud::from_surface(Box::new(tessera_app_test_support::SpyHudSurface(
        Rc::clone(&shown_for),
    )));
    let notifier = Rc::new(RefCell::new(silent_notifier()));
    notifier.borrow_mut().set_style(NotificationStyle::System);
    let published = Rc::new(RefCell::new(Vec::new()));
    tessera_ui::plugin::connect_scheme_changed({
        let published = Rc::clone(&published);
        move |scheme| published.borrow_mut().push(format!("{scheme:?}"))
    });
    tessera_ui::plugin::connect_accent_changed({
        let published = Rc::clone(&published);
        move |accent| published.borrow_mut().push(format!("{accent:?}"))
    });
    let runtime = ManualLoop::default();
    install_loop(
        &runtime,
        Rc::clone(&session),
        Rc::clone(&notifier),
        Rc::new(RefCell::new(Some(hud))),
        DaemonNotifier::with_notify(|_| Ok(())),
        Rc::new(poller::ReadinessGate::new()),
    );
    assert!(runtime.tick());
    assert!(published.borrow().is_empty(), "nothing changed yet");

    std::fs::write(
        dir.path().join("tessera.yml"),
        "layouts: [tall]\nhud-duration-ms: 1800\nnotification-style: hud\ntheme: dark\n\
         accent-follow: false\naccent-color: \"#336699\"\n",
    )
    .unwrap();
    session.borrow_mut().reload_config().expect("the reload");
    assert!(runtime.tick());

    let now = || {
        (
            shown_for.get(),
            notifier.borrow().style(),
            published.borrow().join(" "),
        )
    };
    let expected = (
        Duration::from_millis(1800),
        NotificationStyle::Hud,
        format!("{:?} {:?}", SchemeChoice::Dark, Some([0x33, 0x66, 0x99])),
    );
    assert_eq!(now(), expected);
    assert!(runtime.tick());
    assert_eq!(now(), expected, "the theme and the accent are told once");
}

#[test]
fn notice_press_reaches_the_session_tray_queue_once() {
    use tessera_ui::{
        hud::{HudNotice, NoticeAction},
        toolkit::component::TextRef,
        tray::TrayAction,
    };
    static SCRIPT: Script = Script::new();
    static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));
    let dir = tempfile::tempdir().unwrap();
    let session = Rc::new(RefCell::new(scripted_session(
        dir.path().join("tessera/tessera.yml"),
        &FACTORY,
    )));
    let app = ApplicationHandle::from_runtime(ManualLoop::default());
    let tray = start_tray_loop(&app, &session, "en", crate::platform::wake_channel());
    let strategy = system_notifier(&app, session.borrow().drawn(), &tray);
    let notice = HudNotice::from("Notice".to_string()).with_actions(
        NoticeAction {
            label: TextRef::verbatim("Open"),
            action: TrayAction::OpenPreferences,
        },
        None,
        &Localizer::with_locale("en"),
    );
    strategy.try_deliver("App", &notice).unwrap();
    assert_eq!(
        tray.requests.try_recv().unwrap(),
        TrayAction::OpenPreferences
    );
    assert!(tray.requests.try_recv().is_err());
}

/// In an isolated session, press the first button, the second button and the body of the notice,
/// and then the button Open of the card.
#[test]
#[ignore = "live session with notification access already granted and a focused test window"]
fn notice_buttons_live() {
    use std::{
        sync::Arc,
        time::{Duration, Instant},
    };
    use tessera_ui::{
        hud::{HudNotice, NoticeAction},
        toolkit::{component::TextRef, drawn::DrawnValues},
        tray::TrayAction::*,
    };
    assert!(matches!(
        crate::platform::notification_access(),
        tessera_ui::NotificationAccess::Granted | tessera_ui::NotificationAccess::NotApplicable
    ));
    let selected = crate::platform::select_ui(
        &tessera_config::AppConfig::default(),
        crate::StartupMode::Controller,
    )
    .unwrap();
    assert!(selected.fallback.is_none());
    let app = selected.application;
    app.lifecycle().register().unwrap();
    assert!(!app.lifecycle().is_remote());
    let _hold = app.lifecycle().hold();
    let en = Arc::new(Localizer::with_locale("en"));
    let notice = HudNotice::from("Test notice".to_owned()).with_actions(
        NoticeAction {
            label: TextRef::verbatim("Open"),
            action: OpenPreferences,
        },
        Some(NoticeAction {
            label: TextRef::verbatim("Copy"),
            action: CopyReport,
        }),
        &en,
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let callback: tessera_ui::tray::TrayActionCallback = Arc::new(move |action| {
        let _ = tx.send(action);
    });
    let system = app
        .tray()
        .create_notifier(DrawnValues::DEFAULT, callback.clone());
    let hud = Hud::for_application(&app, Duration::from_secs(6), en, DrawnValues::DEFAULT);
    hud.place_within(tessera_core::geometry::Rect::new(0, 0, 1024, 768).unwrap());
    hud.input().unwrap().bind(callback);
    let result = Rc::new(RefCell::new(Vec::new()));
    let events = result.clone();
    let running = app.clone();
    let mut step = 0;
    let mut since = Instant::now();
    let mut waiting = false;
    app.timers().every(
        Duration::from_millis(100),
        Box::new(move || {
            if !waiting {
                if step == 3 {
                    hud.show(&Hud::tree(&notice));
                } else if let Err(error) = system.try_deliver("Tessera", &notice) {
                    eprintln!("the system took no notice: {error:?}");
                    running.lifecycle().quit();
                    return false;
                }
                since = Instant::now();
                waiting = true;
            }
            if let Ok(action) = rx.try_recv() {
                events.borrow_mut().push(action);
                step += 1;
                waiting = false;
            }
            if step == 4 || since.elapsed() > Duration::from_secs(12) {
                hud.destroy();
                running.lifecycle().quit();
                return false;
            }
            true
        }),
    );
    app.lifecycle().run(&[]);
    assert_eq!(
        *result.borrow(),
        [
            OpenPreferences,
            CopyReport,
            OpenPreferences,
            OpenPreferences
        ]
    );
}

mod stopped;

#[test]
fn broken_configuration_startup_notice_has_both_recovery_actions() {
    let (_dir, session) = session_with_config("window-max-count: ]");
    assert!(recovery_feedback(&session, true, false).is_empty());
    let mut notices = recovery_feedback(&session, false, false);
    assert_eq!(notices.len(), 1);
    let notice = notices.pop().unwrap();
    let (first, second) = notice.actions.unwrap();
    assert_eq!(first.action, tessera_ui::tray::TrayAction::OpenPreferences);
    assert_eq!(
        second.unwrap().action,
        tessera_ui::tray::TrayAction::OpenConfigFile
    );
}

/// Nobody asks for a reload: the loop alone finds the corrected file, within five seconds.
#[test]
fn broken_configuration_the_loop_applies_a_corrected_file_by_itself() {
    let clock = tessera_backend_test_support::FakeClock::new();
    let (dir, mut session) = session_with_config("window-max-count: ]");
    session.set_clock(Box::new(clock.clone()));
    let session = Rc::new(RefCell::new(session));
    let runtime = ManualLoop::default();
    install_loop(
        &runtime,
        Rc::clone(&session),
        Rc::new(RefCell::new(silent_notifier())),
        Rc::default(),
        DaemonNotifier::with_notify(|_| Ok(())),
        Rc::new(poller::ReadinessGate::new()),
    );
    let five_seconds = || {
        for _ in 0..5 {
            clock.advance(std::time::Duration::from_secs(1));
            assert!(runtime.tick());
        }
        let session = session.borrow();
        (
            session.store.fault.is_some(),
            session.state().policy.tiling_enabled,
        )
    };
    assert_eq!(five_seconds(), (true, false));
    std::fs::write(dir.path().join("tessera.yml"), "layouts: [tall]\n").unwrap();
    assert_eq!(five_seconds(), (false, true));
}

#[test]
fn restart_after_loss_reports_the_actual_policy() {
    for enabled in [true, false] {
        let (_dir, session) = session_with_config(&format!("tiling-enabled: {enabled}"));
        let feedback = recovery_feedback(&session, true, true);
        assert_eq!(feedback.len(), 1);
        let key = if enabled {
            "ui-config-resumed"
        } else {
            "ui-config-restarted"
        };
        assert_eq!(feedback[0].text, session.localizer().text(key));
    }
}

/// The control port and an adopted synchronized file reload inside the session, which cannot call
/// the language listeners: the tick after them does.
#[test]
fn a_tick_switches_to_the_language_a_reload_inside_the_session_read() {
    let (dir, session) = session_with_config("language: en\n");
    let session = Rc::new(RefCell::new(session));
    let spoken = Rc::new(RefCell::new(Vec::new()));
    crate::connect_language_changed({
        let spoken = Rc::clone(&spoken);
        move |localizer| spoken.borrow_mut().push(localizer.locale())
    });
    let runtime = ManualLoop::default();
    install_loop(
        &runtime,
        Rc::clone(&session),
        Rc::new(RefCell::new(silent_notifier())),
        Rc::new(RefCell::new(None)),
        DaemonNotifier::with_notify(|_| Ok(())),
        Rc::new(poller::ReadinessGate::new()),
    );
    let reload = |language: &str| {
        std::fs::write(
            dir.path().join("tessera.yml"),
            format!("layouts: [tall]\nlanguage: {language}\n"),
        )
        .unwrap();
        session.borrow_mut().reload_config().expect("the reload");
        assert!(runtime.tick());
    };

    reload("en");
    assert!(spoken.borrow().is_empty(), "the language did not change");

    reload("de");
    assert_eq!(*spoken.borrow(), ["de"]);
    assert_eq!(session.borrow().localizer().locale(), "de");

    reload("de");
    assert_eq!(
        *spoken.borrow(),
        ["de"],
        "the same language rebuilds nothing"
    );
}

#[test]
fn only_controller_start_waits_for_integration() {
    use crate::StartupMode::{Controller, Preferences, PreferencesWindow};
    for mode in [Preferences, PreferencesWindow(None)] {
        wait_without_window(mode, || panic!("interactive start blocked"));
    }
    let mut waited = false;
    wait_without_window(Controller, || waited = true);
    assert!(waited);
}

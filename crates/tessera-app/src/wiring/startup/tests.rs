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
    /// The application actions the loop activated, such as the one that opens the window.
    Rc<RefCell<Vec<String>>>,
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
    fn activate_action(&self, name: &str) {
        self.2.borrow_mut().push(name.to_owned());
    }
    fn add_action(&self, _name: &str, _callback: Rc<dyn Fn()>) {}
    fn has_action(&self, name: &str) -> bool {
        name == tessera_ui::SESSION_CHANGED_ACTION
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
        locale_env: tessera_i18n::LocaleEnv::default,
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
    let notice = HudNotice::told(tessera_ui::toolkit::component::Level::Info, "Notice")
        .with_actions(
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

#[path = "../../../tests/smoke_shared/notice.rs"]
mod notice_live;
use crate::{StartupMode, platform};

#[test]
#[ignore = "interactive desktop with notification access; AppKit needs the signed main-thread harness"]
fn notice_buttons_live() {
    notice_live::run(false, || {});
}

#[test]
#[ignore = "interactive desktop with a focus witness; AppKit needs the signed main-thread harness"]
fn notice_card_focus_live() {
    notice_live::run(true, || {});
}

mod broken_start;
mod stopped;

/// The user turns the extensions of GNOME on in its settings, and nothing connects before the next
/// login. The open About page keeps the reason of the failed install until then, also when another
/// value changes. It is told only once.
#[test]
fn an_open_page_follows_an_integration_that_changed_outside_tessera() {
    use tessera_ui::IntegrationState::{Installed, NextLogin};
    use tessera_ui::preferences::pages::{
        about_state::AboutPageState, driver::PreferencesPage, integration,
    };
    use tessera_ui::toolkit::component::NodeState;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui_test_support::test_support::FakeIntegration;

    /// GNOME without the extension: Preferences open, and no operation is served.
    struct Missing;
    impl tessera_backend::BackendFactory for Missing {
        fn id(&self) -> tessera_backend::BackendSlug {
            tessera_backend::BackendSlug::new("gnome_wayland")
        }
        fn probe(&self) -> tessera_backend::Probe {
            tessera_backend::Probe::unavailable(
                tessera_backend::UnavailableReason::IntegrationAbsent {
                    kind: tessera_backend::IntegrationKind::ShellExtension,
                },
            )
        }
        fn open(
            &self,
            _: &tessera_backend::Probe,
        ) -> Result<Box<dyn tessera_backend::SessionDriver>, BackendError> {
            unreachable!("the probe refuses")
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let provider = FakeIntegration::new(Installed);
    let mut session = scripted_session(dir.path().join("tessera.yml"), &Missing);
    session.bind_ui(UiBinding {
        integration: Some(provider.clone()),
        ..UiBinding::new(tessera_ui::Design::Gnome)
    });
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
    let english = Rc::new(Localizer::with_locale("en"));
    let read = Rc::clone(&session);
    let mut page = AboutPageState::new(
        NodeId::root(Surface::Preferences),
        Rc::new(move || preferences_model(&read.borrow())),
        Rc::clone(&english),
    );
    let sentence = |page: &AboutPageState| {
        let group = integration::group_id(&page.tree().root().id);
        let state = page.tree().get(&group.child("card").child("state"));
        state.and_then(|row| Some(row.text.as_ref()?.resolve(&english)))
    };
    let reason = |page: &AboutPageState| {
        let result = integration::result_id(&page.tree().root().id);
        page.tree().get(&result).and_then(|note| match &note.state {
            NodeState::Text(text) => Some(text.clone()),
            _ => None,
        })
    };
    page.integration_finished(
        tessera_ui::IntegrationAction::Install,
        &Ok(tessera_ui::IntegrationOutcome::AllOff),
    );
    assert!(runtime.tick());
    session
        .borrow_mut()
        .record_preferences_change(SessionChange::Values);
    assert!(runtime.tick());
    page.session_changed();
    let told = runtime.2.borrow().len();
    assert_eq!(sentence(&page), Some(english.text(Installed.message_id())));
    assert_eq!(
        reason(&page),
        Some(english.text("ui-integration-result-all-off"))
    );

    *provider.state.lock().unwrap() = NextLogin;
    for _ in 0..3 {
        assert!(runtime.tick());
        assert_eq!(runtime.2.borrow().len(), told + 1);
    }
    page.session_changed();
    assert_eq!(sentence(&page), Some(english.text(NextLogin.message_id())));
    assert_eq!(reason(&page), None);
}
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
fn a_tick_prefers_tessera_lang_over_the_reloaded_language() {
    let (dir, session) = session_with_config("language: en\n");
    let session = Rc::new(RefCell::new(session));
    let runtime = ManualLoop::default();
    poller::install(poller::PollContext {
        locale_env: || tessera_i18n::LocaleEnv::new(Some("pt-BR"), &[]),
        ..poll_context(
            ApplicationHandle::from_runtime(runtime.clone()),
            Rc::clone(&session),
            Rc::new(RefCell::new(silent_notifier())),
        )
    });

    std::fs::write(
        dir.path().join("tessera.yml"),
        "layouts: [tall]\nlanguage: de\n",
    )
    .unwrap();
    session.borrow_mut().reload_config().expect("the reload");
    assert!(runtime.tick());
    assert_eq!(session.borrow().localizer().locale(), "pt-BR");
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

#[test]
fn notice_focus_rejects_a_transient_switch_even_if_the_snapshot_recovers() {
    use notice_live::{FocusError, check_focus};
    use tessera_backend::{BackendEvent::ActiveWindowChanged, WindowId};
    use tessera_backend_test_support::assert_eq;

    let witness = WindowId::new(1);
    let other = WindowId::new(2);
    let changes = [
        ActiveWindowChanged(Some(other)),
        ActiveWindowChanged(Some(witness)),
    ];
    assert_eq!(check_focus(witness, &[], Some(Some(witness))), Ok(()));
    assert_eq!(check_focus(witness, &[], None), Ok(()));
    assert_eq!(
        check_focus(witness, &changes, Some(Some(witness))),
        Err(FocusError::Lost(other))
    );
    assert_eq!(
        check_focus(witness, &[], Some(Some(other))),
        Err(FocusError::Lost(other))
    );
    assert_eq!(
        check_focus(witness, &[], Some(None)),
        Err(FocusError::Unavailable)
    );
}

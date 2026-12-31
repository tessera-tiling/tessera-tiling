// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tessera_app::wiring::{App, HostServices, StartupEnv, SystemClock};
use tessera_app_test_support::harness::*;
use tessera_backend::BackendRegistry;
use tessera_ui::autostart::{AutostartError, AutostartProvider, AutostartState};
use tessera_ui::preferences::{PreferencesChange, WelcomePress};
use tessera_ui::tray::TrayAction;

struct Login(Arc<AtomicBool>);
impl AutostartProvider for Login {
    fn state(&self) -> AutostartState {
        if self.0.load(Ordering::SeqCst) {
            AutostartState::Enabled
        } else {
            AutostartState::Disabled
        }
    }
    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        self.0.store(true, Ordering::SeqCst);
        Ok(self.state())
    }
    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        self.0.store(false, Ordering::SeqCst);
        Ok(self.state())
    }
}

fn setup() -> (Fixture, Arc<AtomicBool>) {
    setup_with(AutostartState::Disabled, false)
}

fn setup_with(autostart: AutostartState, refuse: bool) -> (Fixture, Arc<AtomicBool>) {
    let mut fx = fixture_off_plan("tiling-enabled: true\n");
    *fx.shared.windows_go_back.lock().unwrap() = false;
    let factory = Box::leak(Box::new(Factory(fx.shared.clone())));
    let on = Arc::new(AtomicBool::new(false));
    let state = on.clone();
    let env = StartupEnv {
        first_question: true,
        autostart,
        host: HostServices {
            autostart: std::rc::Rc::new(move |_| {
                if refuse {
                    Ok(Box::new(Denied))
                } else {
                    Ok(Box::new(Login(state.clone())))
                }
            }),
            ..HostServices::unsupported()
        },
        ..StartupEnv::hermetic()
    };
    fx.session = App::load_with_registry_and_env(
        fx.config.clone(),
        "en",
        &BackendRegistry::new().register(factory),
        Box::new(SystemClock),
        env,
    )
    .unwrap()
    .0;
    (fx, on)
}

#[test]
fn set_autostart_uses_only_the_injected_provider() {
    let (mut fx, on) = setup();
    for value in [true, false] {
        fx.session
            .handle(Input::Preferences(PreferencesChange::SetAutostart(value)))
            .result
            .unwrap();
        assert_eq!(on.load(Ordering::SeqCst), value);
    }
}

#[test]
fn welcome_press_only_explicit_buttons_apply_the_box_once() {
    use tessera_ui::preferences::WelcomePress::*;
    for press in [Arrange, NotNow, Closed] {
        for checked in [true, false] {
            let (mut fx, on) = setup();
            fx.session
                .handle(Input::Preferences(
                    PreferencesChange::SetWelcomeStartAtLogin(checked),
                ))
                .result
                .unwrap();
            assert!(!on.load(Ordering::SeqCst));
            fx.session
                .handle(Input::Preferences(PreferencesChange::PressWelcome(press)))
                .result
                .unwrap();
            assert_eq!(on.load(Ordering::SeqCst), checked && press != Closed);
            assert_eq!(fx.session.state().policy.tiling_enabled, press == Arrange);
            fx.session
                .handle(Input::Preferences(PreferencesChange::PressWelcome(NotNow)))
                .result
                .unwrap();
            assert_eq!(fx.session.state().policy.tiling_enabled, press == Arrange);
        }
    }
}

#[test]
fn welcome_press_external_enable_only_accepts_a_visible_box() {
    for shown in [true, false] {
        let (mut fx, on) = setup();
        if shown {
            fx.session
                .handle(Input::Preferences(PreferencesChange::WelcomeShown))
                .result
                .unwrap();
        }
        fx.session
            .handle(Input::Action("enable-tiling".into()))
            .result
            .unwrap();
        assert_eq!(on.load(Ordering::SeqCst), shown);
    }
}

#[test]
fn welcome_press_tiling_left_off_always_names_a_way_back() {
    let (mut fx, _) = setup();
    let answer = fx
        .session
        .handle(Input::Preferences(PreferencesChange::PressWelcome(
            tessera_ui::preferences::WelcomePress::Closed,
        )));
    assert!(answer.feedback.iter().any(|n| n.text.contains("tiling off")
        && (n.actions.is_some() || n.text.contains("Arrange windows"))));
}

struct Denied;
impl AutostartProvider for Denied {
    fn state(&self) -> AutostartState {
        AutostartState::Disabled
    }
    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        Err(AutostartError::IoFailure("login refused".to_owned()))
    }
    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        panic!("already disabled")
    }
}

#[test]
fn welcome_press_unavailable_provider_leaves_login_untouched() {
    let (mut fx, on) = setup_with(
        AutostartState::Unavailable {
            reason: AutostartError::Unsupported("fixture"),
        },
        false,
    );
    assert_eq!(fx.session.welcome().unwrap().start_at_login, None);
    fx.session
        .handle(Input::Preferences(PreferencesChange::PressWelcome(
            tessera_ui::preferences::WelcomePress::Arrange,
        )))
        .result
        .unwrap();
    assert!(!on.load(Ordering::SeqCst));
    assert!(fx.session.state().policy.tiling_enabled);
}

#[test]
fn welcome_press_refused_login_is_visible_even_when_the_decision_succeeds() {
    use tessera_ui::preferences::WelcomePress;
    for press in [WelcomePress::NotNow, WelcomePress::Arrange] {
        let (mut fx, _) = setup_with(AutostartState::Disabled, true);
        std::fs::write(fx.config.with_file_name("first-arrangement-notice"), "").unwrap();
        fx.session.handle(Input::Start).result.unwrap();
        let answer = fx
            .session
            .handle(Input::Preferences(PreferencesChange::PressWelcome(press)));
        answer.result.unwrap();
        let mut notices = answer.feedback;
        for _ in 0..3 {
            notices.extend(fx.session.handle(Input::Tick).feedback);
        }
        assert!(
            notices.last().unwrap().text.contains("login refused"),
            "{notices:?}"
        );
        assert!(fx.session.welcome().is_none());
        assert_eq!(
            fx.session.config().tiling_enabled,
            press == WelcomePress::Arrange
        );
        if press == WelcomePress::NotNow {
            assert!(
                notices
                    .iter()
                    .any(|n| n.text.contains("tiling off") && n.text.contains("login refused"))
            );
        }
    }
}

#[test]
fn welcome_press_missing_integration_never_writes_the_choice() {
    let (mut fx, on) = setup();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(tessera_backend::BackendEvent::SessionInvalidated {
            epoch: tessera_core::SessionEpoch::initial(),
            reason: tessera_backend::SessionInvalidation::IntegrationLost,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    fx.session
        .handle(Input::Preferences(PreferencesChange::PressWelcome(
            tessera_ui::preferences::WelcomePress::Arrange,
        )))
        .result
        .unwrap();
    assert!(fx.session.welcome().is_some());
    assert!(!fx.session.state().policy.tiling_enabled);
    assert!(!on.load(Ordering::SeqCst));
}

#[test]
fn welcome_press_tray_enable_respects_visibility() {
    for shown in [true, false] {
        let (mut fx, on) = setup();
        if shown {
            fx.session
                .handle(Input::Preferences(PreferencesChange::WelcomeShown))
                .result
                .unwrap();
        }
        fx.session
            .handle(Input::Tray(TrayAction::ToggleTiling))
            .result
            .unwrap();
        assert!(fx.session.welcome().is_none());
        assert_eq!(on.load(Ordering::SeqCst), shown);
    }
}

#[test]
fn welcome_press_off_names_the_tray_or_gives_a_button() {
    for press in [WelcomePress::Closed, WelcomePress::NotNow] {
        for hidden in [false, true] {
            for missing in [false, true] {
                let (mut fx, _) = setup();
                fx.session
                    .handle(Input::Preferences(PreferencesChange::SetHideMenuBarIcon(
                        hidden,
                    )))
                    .result
                    .unwrap();
                if missing {
                    fx.push_event(tessera_backend::BackendEvent::SessionInvalidated {
                        epoch: tessera_core::SessionEpoch::initial(),
                        reason: tessera_backend::SessionInvalidation::IntegrationLost,
                    });
                    fx.session.handle(Input::Tick).result.unwrap();
                }
                let answer = fx
                    .session
                    .handle(Input::Preferences(PreferencesChange::PressWelcome(press)));
                answer.result.unwrap();
                let last = answer.feedback.last().unwrap();
                assert!(last.text.contains("tiling off"), "{last:?}");
                if missing || hidden {
                    assert_eq!(
                        last.actions.as_ref().unwrap().0.action,
                        if missing {
                            TrayAction::OpenWelcome
                        } else {
                            TrayAction::ToggleTiling
                        }
                    );
                } else {
                    assert!(
                        last.text.contains("tray") || last.text.contains("menu bar"),
                        "{last:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn welcome_press_failed_save_survives_following_ticks() {
    for press in [WelcomePress::Arrange, WelcomePress::NotNow] {
        let (mut fx, _) = setup();
        let clock = fx.manual_clock();
        std::fs::write(fx.config.with_file_name("first-arrangement-notice"), "").unwrap();
        fx.session.handle(Input::Start).result.unwrap();
        block_saves(&fx.config);
        let answer = fx
            .session
            .handle(Input::Preferences(PreferencesChange::PressWelcome(press)));
        answer.result.unwrap();
        let mut notices = answer.feedback;
        // A failed save that no answer names waits for the notice that follows the start.
        clock.advance(tessera_core::timing::START_NOTICE_WAIT);
        for _ in 0..3 {
            notices.extend(fx.session.handle(Input::Tick).feedback);
        }
        let last = &notices.last().unwrap().text;
        assert!(
            last.contains("save") || last.contains("write") || last.contains("tessera.yml"),
            "{last}"
        );
        assert!(fx.session.welcome().is_none());
    }
}

#[test]
fn welcome_press_consent_decline_install_and_failure_never_accept_login() {
    use std::time::{Duration, Instant};
    use tessera_ui::{IntegrationError, IntegrationFault, IntegrationHandle, IntegrationState};
    use tessera_ui_test_support::test_support::FakeIntegration;
    for (yes, fail) in [(false, false), (true, false), (true, true)] {
        let (mut fx, on) = setup();
        fx.session
            .handle(Input::Preferences(PreferencesChange::WelcomeShown))
            .result
            .unwrap();
        let mut model = tessera_app::wiring::preferences_model(&fx.session);
        model.welcome.as_mut().unwrap().can_arrange = false;
        model.debug.backend = Some(Default::default());
        let provider = FakeIntegration::new(IntegrationState::Absent);
        if fail {
            *provider.fail.lock().unwrap() = Some(IntegrationError {
                fault: IntegrationFault::Files,
                detail: "denied".into(),
            });
        }
        model.debug.integration = Some(IntegrationHandle::new(provider.clone()));
        let mut install = tessera_ui::preferences::welcome::Install::default();
        assert!(install.ask(&model).is_some());
        assert_eq!(install.answer(&model, yes), yes);
        if yes {
            let start = Instant::now();
            while !install.poll() {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::yield_now();
            }
        }
        assert_eq!(
            provider.applied.load(Ordering::SeqCst),
            if yes { 1 } else { 0 }
        );
        assert!(fx.session.welcome().is_some());
        assert!(!on.load(Ordering::SeqCst));
    }
}

#[test]
fn welcome_press_arrange_with_impossible_minimums_answers_once() {
    let (mut fx, on) = setup();
    std::fs::write(
        &fx.config,
        "layouts: [tall]\nwindow-minimum-width: 700\noverflow-policy: float\n",
    )
    .unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    fx.session.handle(Input::Start).result.unwrap();
    fx.session
        .handle(Input::Preferences(PreferencesChange::PressWelcome(
            WelcomePress::Arrange,
        )))
        .result
        .unwrap();
    assert!(fx.session.welcome().is_none());
    assert!(fx.session.state().policy.tiling_enabled);
    assert!(on.load(Ordering::SeqCst));
}

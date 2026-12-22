// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::harness::*;
use tessera_backend::BackendRegistry;
use tessera_ui::autostart::{AutostartError, AutostartProvider, AutostartState};
use tessera_ui::preferences::PreferencesChange;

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
    let factory = Box::leak(Box::new(Factory(fx.shared.clone())));
    let on = Arc::new(AtomicBool::new(false));
    let state = on.clone();
    let env = StartupEnv {
        first_question: true,
        autostart,
        autostart_provider: std::rc::Rc::new(move |_| {
            if refuse {
                Ok(Box::new(Denied))
            } else {
                Ok(Box::new(Login(state.clone())))
            }
        }),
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
        assert!(notices.iter().any(|n| n.text.contains("login refused")));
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

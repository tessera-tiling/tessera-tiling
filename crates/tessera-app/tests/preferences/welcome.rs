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
    let mut fx = fixture_off_plan("tiling-enabled: true\n");
    let factory = Box::leak(Box::new(Factory(fx.shared.clone())));
    let on = Arc::new(AtomicBool::new(false));
    let state = on.clone();
    let env = StartupEnv {
        first_question: true,
        autostart_provider: std::rc::Rc::new(move |_| Ok(Box::new(Login(state.clone())))),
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

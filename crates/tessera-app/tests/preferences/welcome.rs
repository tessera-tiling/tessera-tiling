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

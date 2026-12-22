// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::harness::*;
use tessera_backend::BackendRegistry;
use tessera_core::commands::Command;

fn waiting() -> Fixture {
    let mut fx = fixture_off_plan("tiling-enabled: true\nfloat-small-windows: false\n");
    std::fs::write(fx.config.with_file_name("welcome-pending"), "").unwrap();
    let factory = Box::leak(Box::new(Factory(fx.shared.clone())));
    fx.session = App::load_with_registry_and_env(
        fx.config.clone(),
        "en",
        &BackendRegistry::new().register(factory),
        Box::new(SystemClock),
        StartupEnv {
            first_question: true,
            ..StartupEnv::hermetic()
        },
    )
    .unwrap()
    .0;
    fx
}

fn still(fx: &Fixture) {
    let log = fx.shared.take();
    assert!(!log.iter().any(|e| e.starts_with("geometry:")), "{log:?}");
    assert!(!fx.session.state().policy.tiling_enabled);
    assert!(fx.config.with_file_name("welcome-pending").exists());
}

#[test]
fn first_question_start_reload_and_tick_preserve_config() {
    let mut fx = waiting();
    for input in [
        Input::Start,
        Input::Reload,
        Input::Tick,
        Input::Action("cycle-layout".into()),
    ] {
        fx.session.handle(input).result.unwrap();
        assert!(fx.session.config().tiling_enabled);
        still(&fx);
    }
}

#[test]
fn first_question_commands_save_even_an_unchanged_switch() {
    for (input, enabled) in [
        (Input::Action("enable-tiling".into()), true),
        (Input::Command(Command::DisableTiling), false),
        (Input::Command(Command::ToggleTiling), true),
    ] {
        let mut fx = waiting();
        fx.session.handle(input).result.unwrap();
        assert_eq!(fx.session.state().policy.tiling_enabled, enabled);
        assert!(!fx.config.with_file_name("welcome-pending").exists());
        assert!(
            std::fs::read_to_string(fx.config)
                .unwrap()
                .contains(&format!("tiling-enabled: {enabled}"))
        );
    }
}

#[test]
fn first_question_save_failure_is_visible_and_keeps_the_marker() {
    let mut fx = waiting();
    block_saves(&fx.config);
    let result = fx.session.handle(Input::Command(Command::DisableTiling));
    assert!(!result.feedback.is_empty());
    still(&fx);
}

#[test]
fn first_question_at_login_only_presents_once() {
    let mut fx = waiting();
    fx.session.wait_for_welcome_at_login();
    assert!(fx.session.take_welcome_at_login());
    assert!(!fx.session.take_welcome_at_login());
}

#[test]
fn first_question_at_login_ignores_a_closed_question() {
    let mut fx = waiting();
    fx.session.wait_for_welcome_at_login();
    fx.session
        .handle(Input::Command(Command::DisableTiling))
        .result
        .unwrap();
    assert!(!fx.session.take_welcome_at_login());
}

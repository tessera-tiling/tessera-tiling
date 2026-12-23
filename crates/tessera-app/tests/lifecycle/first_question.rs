// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::harness::*;
use tessera_backend::BackendRegistry;
use tessera_core::commands::Command;

fn waiting() -> Fixture {
    let mut fx = fixture_off_plan("tiling-enabled: true\nfloat-small-windows: false\n");
    std::fs::write(fx.config.with_file_name("welcome-pending"), "").unwrap();
    restart(&mut fx);
    fx
}

fn restart(fx: &mut Fixture) {
    let factory = Box::leak(Box::new(Factory(fx.shared.clone())));
    let mut env = StartupEnv::hermetic();
    env.detect_first_start(&fx.config, None);
    fx.session = App::load_with_registry_and_env(
        fx.config.clone(),
        "en",
        &BackendRegistry::new().register(factory),
        Box::new(SystemClock),
        env,
    )
    .unwrap()
    .0;
}

fn still(fx: &Fixture) {
    let log = fx.shared.take();
    assert!(
        !log.iter()
            .any(|e| ["geometry:", "minimize:", "move_workspace:", "sticky:"]
                .iter()
                .any(|prefix| e.starts_with(prefix))),
        "{log:?}"
    );
    assert!(!fx.session.state().policy.tiling_enabled);
    assert!(fx.config.with_file_name("welcome-pending").exists());
}

#[rstest::rstest]
#[case::start(Input::Start)]
#[case::reload(Input::Reload)]
#[case::tick(Input::Tick)]
#[case::command_line(Input::Action("cycle-layout".into()))]
#[case::tray(Input::Tray(TrayAction::Reevaluate))]
fn first_question_preserves_config_on_each_route(#[case] input: Input) {
    let mut fx = waiting();
    if !matches!(input, Input::Start) {
        fx.session.handle(Input::Start).result.unwrap();
        fx.shared.take();
    }
    fx.session.handle(input).result.unwrap();
    assert!(fx.session.welcome().is_some());
    assert!(fx.session.config().tiling_enabled);
    still(&fx);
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

fn date_settings(fx: &Fixture, seconds: u64) {
    use std::time::{Duration, SystemTime};
    for (file, time) in [
        (fx.config.with_file_name("welcome-pending"), 100),
        (fx.config.clone(), seconds),
    ] {
        std::fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000 + time))
            .unwrap();
    }
}

#[test]
fn first_question_newer_manual_choice_survives_load_reload_and_save() {
    for enabled in [false, true] {
        for load in [false, true] {
            let mut fx = waiting();
            block_saves(&fx.config);
            let command = if enabled {
                Command::EnableTiling
            } else {
                Command::DisableTiling
            };
            // The feedback about the blocked file is not the subject here.
            let _ = fx.session.handle(Input::Command(command));
            let marker = fx.config.with_file_name("welcome-pending");
            assert_eq!(
                std::fs::read_to_string(&marker).unwrap(),
                if enabled { "on" } else { "off" }
            );
            std::fs::remove_dir(&fx.config).unwrap();
            std::fs::write(&fx.config, format!("tiling-enabled: {}\n", !enabled)).unwrap();
            date_settings(&fx, 200);
            if load {
                restart(&mut fx);
                assert_eq!(fx.session.config().tiling_enabled, !enabled);
            }
            fx.session.handle(Input::Reload).result.unwrap();
            assert_eq!(fx.session.config().tiling_enabled, !enabled);
            assert!(!marker.exists());
            fx.session.save().unwrap();
            restart(&mut fx);
            assert_eq!(fx.session.config().tiling_enabled, !enabled);
            assert!(fx.session.welcome().is_none());
        }
    }
}

#[test]
fn first_question_save_failure_remembers_off_across_restart() {
    let mut fx = waiting();
    let previous = std::fs::read(&fx.config).unwrap();
    block_saves(&fx.config);
    let result = fx.session.handle(Input::Command(Command::DisableTiling));
    assert!(!result.feedback.is_empty());
    assert!(fx.session.welcome().is_none());
    still(&fx);
    std::fs::remove_dir(&fx.config).unwrap();
    std::fs::write(&fx.config, previous).unwrap();
    date_settings(&fx, 0);
    restart(&mut fx);
    fx.session.handle(Input::Start).result.unwrap();
    assert!(fx.session.welcome().is_none());
    still(&fx);
    fx.session.handle(Input::Reload).result.unwrap();
    still(&fx);
    fx.session.save().unwrap();
    assert!(!fx.config.with_file_name("welcome-pending").exists());
    restart(&mut fx);
    assert!(!fx.session.config().tiling_enabled);
    assert!(fx.session.welcome().is_none());
}

#[test]
fn first_question_save_failure_remembers_on_across_restart() {
    let mut fx = waiting();
    block_saves(&fx.config);
    fx.session
        .handle(Input::Command(Command::EnableTiling))
        .result
        .unwrap();
    std::fs::remove_dir(&fx.config).unwrap();
    std::fs::write(&fx.config, "tiling-enabled: false\n").unwrap();
    date_settings(&fx, 100);
    restart(&mut fx);
    assert!(fx.session.welcome().is_none());
    assert!(fx.session.config().tiling_enabled);
}

#[test]
fn first_question_at_login_only_presents_once() {
    let mut fx = waiting();
    fx.session.wait_for_welcome_at_login();
    assert_eq!(
        fx.session.take_welcome_action(),
        Some(tessera_ui::PREFERENCES_ACTION)
    );
    assert_eq!(fx.session.take_welcome_action(), None);
}

#[test]
fn first_question_at_login_ignores_a_closed_question() {
    let mut fx = waiting();
    fx.session.wait_for_welcome_at_login();
    fx.session
        .handle(Input::Command(Command::DisableTiling))
        .result
        .unwrap();
    assert_eq!(fx.session.take_welcome_action(), None);
}

use tessera_backend::{BackendEvent as Event, SessionInvalidation as Reason, ShortcutAction};
use tessera_core::SessionEpoch;
use tessera_ui::preferences::PreferencesChange as Change;
use tessera_ui::tray::TrayAction;

fn tick(fx: &mut Fixture, event: Event) {
    fx.shared.events.lock().unwrap().push(event);
    let handled = fx.session.handle(Input::Tick);
    handled.result.unwrap();
    assert!(
        !handled
            .feedback
            .iter()
            .any(|notice| notice.text.to_lowercase().contains("resumed"))
    );
}

#[rstest::rstest]
#[case::shortcut(Event::ShortcutTriggered(ShortcutAction::CycleLayoutForward))]
#[case::monitor(Event::OutputsChanged)]
fn first_question_backend_event_does_not_vote(#[case] event: Event) {
    let mut fx = waiting();
    fx.session.handle(Input::Start).result.unwrap();
    fx.shared.take();
    tick(&mut fx, event);
    assert!(fx.session.welcome().is_some());
    still(&fx);
}

#[rstest::rstest]
#[case::permission(Reason::PermissionGranted)]
#[case::reconnect(Reason::IntegrationLost)]
fn first_question_reconnect_preserves_the_hold(#[case] reason: Reason) {
    let mut fx = waiting();
    fx.session.handle(Input::Start).result.unwrap();
    fx.shared.take();
    let epoch = SessionEpoch::initial();
    tick(&mut fx, Event::SessionInvalidated { epoch, reason });
    tick(&mut fx, Event::SnapshotReady { epoch, sequence: 1 });
    assert!(fx.session.welcome().is_some());
    still(&fx);
}

#[test]
fn first_question_disable_during_outage_is_saved_and_stays_off() {
    let mut fx = waiting();
    fx.session.handle(Input::Start).result.unwrap();
    let epoch = SessionEpoch::initial();
    tick(
        &mut fx,
        Event::SessionInvalidated {
            epoch,
            reason: Reason::IntegrationLost,
        },
    );
    assert!(!fx.session.welcome().unwrap().can_arrange);
    fx.session
        .handle(Input::Command(Command::DisableTiling))
        .result
        .unwrap();
    assert!(!fx.config.with_file_name("welcome-pending").exists());
    assert!(!fx.session.config().tiling_enabled);
    tick(&mut fx, Event::SnapshotReady { epoch, sequence: 1 });
    assert!(!fx.shared.take().iter().any(|s| s.starts_with("geometry:")));
}

#[test]
fn first_question_only_switch_edits_decide() {
    for enabled in [true, false] {
        let mut fx = waiting();
        fx.session
            .handle(Input::Preferences(Change::SetMouseFollowsFocus(true)))
            .result
            .unwrap();
        still(&fx);
        fx.session
            .handle(Input::Preferences(Change::SetTilingEnabled(enabled)))
            .result
            .unwrap();
        assert!(fx.session.welcome().is_none());
        assert_eq!(fx.session.config().tiling_enabled, enabled);
    }
}

#[test]
fn first_question_tray_switch_accepts_and_saves() {
    let mut fx = waiting();
    fx.session
        .handle(Input::Tray(TrayAction::ToggleTiling))
        .result
        .unwrap();
    assert!(fx.session.state().policy.tiling_enabled);
    assert!(!fx.config.with_file_name("welcome-pending").exists());
}

#[test]
fn first_question_at_login_waits_for_reconnection() {
    let mut fx = waiting();
    let epoch = SessionEpoch::initial();
    tick(
        &mut fx,
        Event::SessionInvalidated {
            epoch,
            reason: Reason::IntegrationLost,
        },
    );
    fx.session.wait_for_welcome_at_login();
    assert_eq!(fx.session.take_welcome_action(), None);
    tick(&mut fx, Event::SnapshotReady { epoch, sequence: 1 });
    assert_eq!(
        fx.session.take_welcome_action(),
        Some(tessera_ui::PREFERENCES_ACTION)
    );
    still(&fx);
}

#[test]
fn first_question_quit_is_not_an_answer() {
    let mut fx = waiting();
    let saved = std::fs::read(&fx.config).unwrap();
    fx.session
        .handle(Input::Tray(TrayAction::Quit))
        .result
        .unwrap();
    assert_eq!(std::fs::read(&fx.config).unwrap(), saved);
    still(&fx);
}

#[test]
fn first_question_window_appearing_with_sticky_rule_is_not_moved() {
    check_new_window("floating:\n  - id: Gimp\n    sticky: true\n");
}

#[test]
fn first_question_window_appearing_with_placement_rule_is_not_moved() {
    check_new_window(
        "floating:\n  - id: Gimp\n    float-placement: { x_percent: 20, y_percent: 20, width_percent: 40, height_percent: 40 }\n",
    );
}

#[test]
fn first_question_window_appearing_with_workspace_rule_is_not_moved() {
    check_new_window("workspace-assignments:\n  - id: Gimp\n    workspace: 2\n");
}

fn check_new_window(rule: &str) {
    let mut fx = waiting();
    std::fs::write(&fx.config, format!("tiling-enabled: true\n{rule}")).unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    if rule.starts_with("workspace-assignments") {
        assert_eq!(fx.session.config().window_workspaces().len(), 1);
    }
    fx.session.handle(Input::Start).result.unwrap();
    let mut new = snapshot();
    let added = window(71, SCREEN_A, rect(35, 50, 600, 400));
    let id = added.window;
    new.windows.push(added);
    *fx.shared.inventory.lock().unwrap() = Some(new);
    fx.shared.metadata.lock().unwrap().insert(
        id,
        tessera_backend::facets::WindowMetadata {
            class: "Gimp".into(),
            instance: "gimp".into(),
            ..Default::default()
        },
    );
    tick(&mut fx, Event::WindowAppeared(id));
    let log = fx.shared.take();
    assert!(
        !log.iter().any(|e| e.starts_with("geometry:")
            || e.contains("sticky")
            || e.starts_with("move_workspace:")),
        "{log:?}"
    );
    still(&fx);
}

#[test]
fn first_question_missing_step_returns_to_welcome_without_a_second_save() {
    let mut fx = waiting();
    tick(
        &mut fx,
        Event::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: Reason::IntegrationLost,
        },
    );
    let response = fx.session.handle(Input::Preferences(Change::PressWelcome(
        tessera_ui::preferences::WelcomePress::NotNow,
    )));
    response.result.unwrap();
    assert!(response.feedback.last().unwrap().actions.is_some());
    let saved = std::fs::read(&fx.config).unwrap();
    fx.session
        .handle(Input::Tray(TrayAction::OpenWelcome))
        .result
        .unwrap();
    assert_eq!(
        fx.session.take_welcome_action(),
        Some(tessera_ui::PREFERENCES_ACTION)
    );
    assert!(!fx.session.welcome().unwrap().can_arrange);
    fx.session
        .handle(Input::Preferences(Change::PressWelcome(
            tessera_ui::preferences::WelcomePress::Closed,
        )))
        .result
        .unwrap();
    assert!(fx.session.welcome().is_none());
    assert_eq!(saved, std::fs::read(&fx.config).unwrap());
}

#[test]
fn first_question_enable_applies_window_limit_only_after_the_answer() {
    let mut fx = waiting();
    let mut inventory = snapshot();
    inventory.windows = (1..=5)
        .map(|id| window(id, SCREEN_A, rect(0, 0, 500, 800)))
        .collect();
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    std::fs::write(
        &fx.config,
        "tiling-enabled: true\nlayouts:\n  - tall\nwindow-max-count: 3\n",
    )
    .unwrap();
    restart(&mut fx);
    fx.session.handle(Input::Start).result.unwrap();
    let pending = fx.shared.take();
    assert!(
        !pending
            .iter()
            .any(|s| s.starts_with("minimize:") || s.starts_with("geometry:")),
        "{pending:?}"
    );
    fx.session
        .handle(Input::Action("enable-tiling".into()))
        .result
        .unwrap();
    let sent = fx.shared.take();
    assert_eq!(
        sent.iter().filter(|s| s.starts_with("minimize:")).count(),
        2,
        "{sent:?}"
    );
    assert!(sent.iter().any(|s| s.starts_with("geometry:")), "{sent:?}");
    assert!(fx.session.welcome().is_none());
    assert!(!fx.config.with_file_name("welcome-pending").exists());
}

#[test]
fn first_question_enable_floats_overflow_and_arranges_the_rest() {
    let mut fx = waiting();
    use tessera_backend::facets::{MinimumClientSize, WindowMetadata};
    for win in &snapshot().windows[..2] {
        fx.shared.metadata.lock().unwrap().insert(
            win.window,
            WindowMetadata {
                minimum_size: Some(MinimumClientSize {
                    width: 700,
                    height: 100,
                }),
                ..Default::default()
            },
        );
    }
    std::fs::write(&fx.config, "layouts: [tall]\noverflow-policy: float\n").unwrap();
    restart(&mut fx);
    fx.session.handle(Input::Start).result.unwrap();
    still(&fx);
    fx.session
        .handle(Input::Action("enable-tiling".into()))
        .result
        .unwrap();
    let log = fx.shared.take();
    assert!(fx.session.welcome().is_none());
    assert!(!fx.config.with_file_name("welcome-pending").exists());
    assert!(fx.session.overflow_retiles() > 0, "{log:?}");
    assert_eq!(
        log.iter()
            .filter(|entry| entry.starts_with("geometry:"))
            .count(),
        2,
        "{log:?}"
    );
}

#[test]
fn first_question_existing_settings_do_not_create_markers_even_on_failure() {
    for contents in [b"[".as_slice(), &[0xff], b"tiling-enabled: false"] {
        let fx = fixture_off_plan("");
        std::fs::write(&fx.config, contents).unwrap();
        let mut env = StartupEnv::hermetic();
        env.detect_first_start(&fx.config, None);
        assert!(!env.first_question);
        assert!(!fx.config.with_file_name("welcome-pending").exists());
        let factory = Box::leak(Box::new(Factory(fx.shared.clone())));
        let loaded = App::load_with_registry_and_env(
            fx.config.clone(),
            "en",
            &BackendRegistry::new().register(factory),
            Box::new(SystemClock),
            env,
        );
        let (mut session, _) = loaded.unwrap();
        session.wait_for_welcome_at_login();
        assert!(!session.take_welcome_at_login());
        assert!(session.welcome().is_none());
        assert_eq!(std::fs::read(&fx.config).unwrap(), contents);
    }
}

#[test]
fn first_question_at_login_corrected_existing_settings_do_not_prompt() {
    let mut fx = fixture_off_plan("tiling-enabled: false");
    std::fs::write(&fx.config, "[").unwrap();
    assert!(fx.session.handle(Input::Reload).result.is_err());
    fx.session.wait_for_welcome_at_login();
    assert_eq!(fx.session.take_welcome_action(), None);
    std::fs::write(&fx.config, "tiling-enabled: false").unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    assert_eq!(fx.session.take_welcome_action(), None);
    restart(&mut fx);
    fx.session.wait_for_welcome_at_login();
    assert_eq!(fx.session.take_welcome_action(), None);
}

#[test]
fn first_question_pending_fault_never_requests_welcome_at_login() {
    let mut fx = waiting();
    std::fs::write(&fx.config, "[").unwrap();
    restart(&mut fx);
    fx.session.wait_for_welcome_at_login();
    assert!(fx.session.welcome().is_none());
    assert_eq!(fx.session.take_welcome_action(), None);
    std::fs::write(&fx.config, "tiling-enabled: true").unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    assert_eq!(fx.session.take_welcome_action(), None);
    assert!(fx.session.welcome().is_some());
    still(&fx);
}

mod tray_welcome;

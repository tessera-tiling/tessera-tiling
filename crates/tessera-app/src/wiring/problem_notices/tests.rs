// SPDX-License-Identifier: GPL-3.0-or-later
use crate::wiring::{Input, session_helpers::session_with_config};
use std::{fs, time::Duration};
use tessera_backend_test_support::FakeClock;
use tessera_ui::PreferencesChange;

#[test]
fn problem_notice_joins_late_refusal_and_cannot_rewrite_the_file() {
    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    let path = app.store.path().to_owned();
    let original = fs::read(&path).unwrap();
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    assert!(app.handle(Input::Language("en".into())).feedback.is_empty());
    assert!(app.handle(Input::Start).feedback.is_empty());
    clock.advance(Duration::from_secs(1));
    let binding = app
        .configured_shortcuts()
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    app.shortcuts.registration = Some(vec![tessera_backend::BindingCollision {
        binding,
        owner: tessera_backend::BindingOwner::Occupied {
            owner: Some("private title".into()),
        },
    }]);
    app.problems.first_failure = Some("timeout".into());
    assert!(app.handle(Input::Language("en".into())).feedback.is_empty());
    clock.advance(Duration::from_secs(1));
    let answer = app.handle(Input::Language("en".into()));
    assert_eq!(answer.feedback.len(), 1);
    let notice = &answer.feedback[0];
    assert!(
        notice.text.contains("3 notices at start"),
        "{}",
        notice.text
    );
    assert!(!notice.text.contains("private title"));
    assert!(notice.actions.is_some());
    assert!(
        app.handle(Input::Reload)
            .feedback
            .iter()
            .all(|n| !n.unasked)
    );
    app.handle(Input::Shutdown).result.unwrap();
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn problem_notice_waits_for_the_action_ending_presentation() {
    for fixed in [false, true] {
        let (_home, mut app) = session_with_config("");
        app.state.presentation_mode = true;
        app.store.last_write_failure = Some("disk full".into());
        app.problems.found(app.clock.now());
        assert!(app.handle(Input::Language("en".into())).feedback.is_empty());
        if fixed {
            app.save().unwrap();
        }
        let reply = app.handle(Input::Action("toggle-presentation-mode".into()));
        reply.result.unwrap();
        assert_eq!(reply.feedback.iter().any(|notice| notice.unasked), !fixed);
    }
}

#[test]
fn problem_notice_reload_refuses_broken_edit_and_applies_repair() {
    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    let path = app.store.path().to_owned();
    let reload = || Input::Preferences(PreferencesChange::ReloadConfiguration);
    assert!(app.handle(reload()).result.is_ok());
    fs::write(&path, "layouts: [tall").unwrap();
    assert!(app.handle(reload()).result.is_err());
    assert!(!app.store.file_warnings.is_empty());
    fs::write(path, "window-margin-size: 17\n").unwrap();
    app.handle(reload()).result.unwrap();
    assert!(app.store.file_warnings.is_empty());
    assert_eq!(app.store.config.window_margin_size, 17);
}

// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Input, TrayAction, fixture_off_plan, restart};

#[rstest::rstest]
#[case::existing_installation(false)]
#[case::pending_question(true)]
fn broken_file_answers_without_opening_or_writing(#[case] pending: bool) {
    let mut fx = fixture_off_plan("tiling-enabled: false\n");
    let marker = fx.config.with_file_name("welcome-pending");
    if pending {
        std::fs::write(&marker, "").unwrap();
    }
    let broken = b"window-max-count: ]\n";
    std::fs::write(&fx.config, broken).unwrap();
    restart(&mut fx);

    let answer = fx.session.handle(Input::Tray(TrayAction::OpenWelcome));
    let error = answer.result.unwrap_err();
    assert_eq!(error.message_id(), tessera_i18n::ids::ERROR_CONFIG_PAUSED);
    assert_eq!(answer.feedback.len(), 1);
    assert_eq!(
        answer.feedback[0].text,
        error.render(fx.session.localizer())
    );
    assert!(fx.session.welcome().is_none());
    assert!(fx.session.take_welcome_action().is_none());
    assert_eq!(std::fs::read(&fx.config).unwrap(), broken);
    assert_eq!(marker.exists(), pending);
}

#[rstest::rstest]
#[case::first_start(true)]
#[case::revisit(false)]
fn available_welcome_opens_once(#[case] missing: bool) {
    let mut fx = fixture_off_plan("tiling-enabled: false\n");
    if missing {
        std::fs::remove_file(&fx.config).unwrap();
    }
    restart(&mut fx);
    assert_eq!(fx.session.welcome().is_some(), missing);
    let before = std::fs::read(&fx.config).ok();

    let answer = fx.session.handle(Input::Tray(TrayAction::OpenWelcome));
    answer.result.unwrap();
    assert!(answer.feedback.is_empty());
    assert_eq!(
        fx.session.take_welcome_action(),
        Some(tessera_ui::PREFERENCES_ACTION)
    );
    assert!(fx.session.take_welcome_action().is_none());
    assert_eq!(std::fs::read(&fx.config).ok(), before);
}

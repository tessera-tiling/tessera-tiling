// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::{cell::RefCell, rc::Rc};
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::{Recorder, block_saves};

/// The disk goes on refusing: the window answers each change, and the notice comes for the first
/// one only, also while Tessera tries the save again by itself.
#[test]
fn problem_notice_of_a_refused_write_is_told_once_for_every_change() {
    let (_home, mut app) = session_with_config("");
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    block_saves(app.store.path());
    let titles = ["ui-about-warning-save-failed-title", "hud-problem-sizes"]
        .map(|id| app.localizer().text(id));
    let general = crate::wiring::preferences_model(&app).general;
    let app = Rc::new(RefCell::new(app));
    let recorder = Rc::new(Recorder::default());
    let notifier = tessera_ui::Notifier::with_strategies(
        tessera_settings::NotificationStyle::System,
        recorder.clone(),
        recorder.clone(),
    );
    let change = crate::wiring::preferences_on_change(
        Rc::clone(&app),
        Rc::default(),
        Rc::new(RefCell::new(notifier)),
        Rc::new(std::cell::Cell::new("en")),
        tessera_i18n::LocaleEnv::default(),
    );

    let mut told = Vec::new();
    for wanted in [
        PreferencesChange::SetWindowMargins(!general.window_margins),
        PreferencesChange::SetNewWindowsToMain(!general.new_windows_to_main),
    ] {
        let refused = change(wanted.clone()).expect_err("the disk refuses");
        assert!(refused.is_not_saved(), "{wanted:?}: {refused:?}");
        for _ in 0..3 {
            clock.advance(Duration::from_secs(60));
            let later = app.borrow_mut().handle(Input::Tick).feedback;
            told.extend(later.into_iter().map(|notice| notice.text));
        }
        told.append(&mut recorder.0.borrow_mut());
        let notices = told
            .iter()
            .filter(|text| titles.iter().any(|title| text.starts_with(title)))
            .count();
        assert_eq!(notices, 1, "after {wanted:?}: {told:?}");
    }
}

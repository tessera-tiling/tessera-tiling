// SPDX-License-Identifier: GPL-3.0-or-later
//! What the window context floats when an edit cannot be written. Runs on any host.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::SessionTerms;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::window_controller::{WindowController, WindowInput};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::id::{NodeId, Surface};

/// The toast the window floats after the same unwritable change was sent twice: its text, and
/// whether it reports a failure. The failed retry is no news, so the toast stays the first one.
fn failed_write_toast(change: PreferencesChange) -> (String, bool) {
    let window = NodeId::root(Surface::Preferences).child("window");
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut ctx = WindowController::new(
        NoticesState::new(window.clone(), window.child("content"), false, false),
        SessionTerms::default(),
        Rc::clone(&localizer),
    );
    let mut host = Vec::new();
    ctx.handle(WindowInput::Open { page: None }, &mut host);
    let mut fail = |ctx: &mut WindowController| {
        ctx.handle(WindowInput::Submit(change.clone()), &mut host);
        ctx.handle(
            WindowInput::ChangeAnswered(
                change.clone(),
                Err(ChangeFailure::NotSaved {
                    message: "Could not save.".to_owned(),
                    detail: "EACCES".to_owned(),
                }),
            ),
            &mut host,
        );
    };
    fail(&mut ctx);
    let first = ctx
        .notices()
        .toast()
        .expect("a failed write floats a toast");
    fail(&mut ctx);
    assert_eq!(
        ctx.notices().toast().map(|toast| toast.id),
        Some(first.id.clone()),
        "a failed retry is no news: the toast stays"
    );
    (
        first.text.expect("the toast has text").resolve(&localizer),
        first.level == Level::Failure,
    )
}

#[test]
fn a_refused_rule_switch_toast_says_the_rule_keeps_its_previous_state() {
    use tessera_ui::preferences::RuleSource;

    for source in [
        RuleSource::Floating { index: 0 },
        RuleSource::Assignment { index: 0 },
    ] {
        assert_eq!(
            PreferencesChange::SetRuleEnabled {
                source,
                enabled: false,
            }
            .not_saved_toast_id(),
            tessera_i18n::ids::UI_FEEDBACK_RULE_NOT_SAVED_TOAST,
        );
        assert_eq!(
            failed_write_toast(PreferencesChange::SetRuleEnabled {
                source,
                enabled: false,
            }),
            (
                Localizer::with_locale("en").text("ui-feedback-rule-not-saved-toast"),
                true,
            ),
        );
    }
}

#[test]
fn another_unsaved_change_keeps_the_applies_now_toast() {
    assert_eq!(
        PreferencesChange::SetMouseFollowsFocus(true).not_saved_toast_id(),
        tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED_TOAST,
    );
    assert_eq!(
        failed_write_toast(PreferencesChange::SetMouseFollowsFocus(true)),
        (
            Localizer::with_locale("en").text("ui-feedback-not-saved-toast"),
            true,
        ),
    );
}

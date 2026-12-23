// SPDX-License-Identifier: GPL-3.0-or-later
//! The context every library's window reports through, with no widget type: the answers of the
//! session land in the core's notices, the failure line reads as text and its retry sends the
//! same change again.

use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange};
use tessera_ui::toolkit::component::{Level, TextRef};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::view_model::UiModel;

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn change() -> PreferencesChange {
    PreferencesChange::SetHudDuration(3000)
}

/// A session that answers each change with the next result of `answers`, then accepts.
struct Rig {
    ctx: WindowSession,
    sent: Rc<RefCell<Vec<PreferencesChange>>>,
    answers: Rc<RefCell<Vec<Result<(), ChangeFailure>>>>,
}

fn rig() -> Rig {
    rig_with_notices(notices_without_saved_toast())
}

fn rig_with_saved_toast() -> Rig {
    rig_with_notices(notices_with_saved_toast())
}

fn notices_without_saved_toast() -> NoticesState {
    NoticesState::new(window(), window().child("content"), false, true)
}

fn notices_with_saved_toast() -> NoticesState {
    NoticesState::new(window(), window().child("content"), true, true)
}

fn rig_with_notices(notices: NoticesState) -> Rig {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let answers = Rc::new(RefCell::new(Vec::<Result<(), ChangeFailure>>::new()));
    let snapshot = UiModel::for_locale("en").preferences;
    let ctx = WindowSession::new(
        Rc::new(Localizer::with_locale("en")),
        {
            let (sent, answers) = (Rc::clone(&sent), Rc::clone(&answers));
            Rc::new(move |change| {
                sent.borrow_mut().push(change);
                let mut answers = answers.borrow_mut();
                if answers.is_empty() {
                    Ok(())
                } else {
                    answers.remove(0)
                }
            })
        },
        Rc::new(move || snapshot.clone()),
        notices,
    );
    Rig { ctx, sent, answers }
}

fn not_saved(message: &str) -> ChangeFailure {
    ChangeFailure::NotSaved {
        message: message.to_owned(),
        detail: "EACCES".to_owned(),
    }
}

#[test]
fn a_saved_change_leaves_the_failure_line_empty_and_floats_the_saved_toast() {
    let rig = rig_with_saved_toast();
    assert_eq!(rig.ctx.emit(change()), Ok(()));
    assert_eq!(rig.ctx.feedback_text(), "");
    assert!(rig.ctx.feedback_action_text().is_none());
    let toast = rig.ctx.toast().expect("a saved change floats the toast");
    assert_eq!(toast.level, Level::Info);
}

#[test]
fn a_refused_change_shows_its_reason_and_the_retry_sends_it_again() {
    let rig = rig();
    rig.answers
        .borrow_mut()
        .push(Err(ChangeFailure::Rejected("too long".to_owned())));
    assert_eq!(
        rig.ctx.emit(change()),
        Err(ChangeFailure::Rejected("too long".to_owned())),
        "the context hands the session's refusal back"
    );
    assert!(
        rig.ctx.feedback_text().contains("too long"),
        "the line says why: {}",
        rig.ctx.feedback_text()
    );
    assert_eq!(
        rig.ctx.feedback_action_text(),
        Some(rig.ctx.text("ui-feedback-retry"))
    );

    assert!(rig.ctx.retry(), "the band was there to press");
    assert_eq!(*rig.sent.borrow(), [change(), change()]);
    assert_eq!(
        rig.ctx.feedback_text(),
        "",
        "the saved retry clears the line"
    );
    assert_eq!(
        rig.ctx.announcement(),
        Some(rig.ctx.text("ui-feedback-retry-saved"))
    );
    assert!(!rig.ctx.retry(), "no band, nothing to press");
}

#[test]
fn a_write_failure_leads_with_the_sessions_sentence_and_keeps_its_retry_until_saved() {
    let rig = rig();
    let message = "backend failure";
    rig.answers
        .borrow_mut()
        .extend([Err(not_saved(message)), Err(not_saved(message))]);
    let _ = rig.ctx.emit(change());
    let text = rig.ctx.feedback_text();
    assert_eq!(
        rig.ctx.feedback_lines(),
        [
            message.to_owned(),
            rig.ctx.text("ui-feedback-not-saved-detail-hint")
        ]
    );

    // A retry that fails again keeps the line and says so.
    assert!(rig.ctx.retry());
    assert_eq!(rig.ctx.feedback_text(), text);
    assert_eq!(
        rig.ctx.announcement(),
        Some(rig.ctx.text("ui-feedback-retry-failed"))
    );

    assert!(rig.ctx.retry());
    assert_eq!(rig.ctx.feedback_text(), "");
    assert_eq!(rig.sent.borrow().len(), 3);
}

#[test]
fn the_press_of_the_bands_button_reaches_the_state_through_the_node_event() {
    let rig = rig();
    rig.answers
        .borrow_mut()
        .push(Err(ChangeFailure::Rejected("no".to_owned())));
    let _ = rig.ctx.emit(change());
    let band = rig.ctx.band().expect("the refusal shows the band");
    let button = band.children.last().expect("the band ends with its button");

    assert!(
        !rig.ctx.on_notice_event(&window(), Edit::Press),
        "a node outside the notices is not theirs"
    );
    assert!(
        !rig.ctx.on_notice_event(&button.id, Edit::Toggle(true)),
        "only a press retries"
    );
    assert!(rig.ctx.on_notice_event(&button.id, Edit::Press));
    assert_eq!(rig.sent.borrow().len(), 2);
}

#[test]
fn a_refusal_that_waits_on_a_permission_offers_opening_the_permissions_page_instead_of_a_retry() {
    let rig = rig();
    rig.answers
        .borrow_mut()
        .push(Err(ChangeFailure::NeedsPermission(
            "Needs access.".to_owned(),
        )));
    let _ = rig.ctx.emit(change());
    assert_eq!(
        rig.ctx.feedback_action_text(),
        Some(rig.ctx.text("ui-feedback-open-permissions"))
    );

    assert!(rig.ctx.retry());
    assert_eq!(rig.sent.borrow().len(), 1, "the change is not sent again");
}

#[test]
fn every_part_that_shows_the_notices_is_told_after_each_change_of_them() {
    let rig = rig_with_saved_toast();
    let told = Rc::new(Cell::new(0));
    rig.ctx.on_notices({
        let told = Rc::clone(&told);
        move || told.set(told.get() + 1)
    });
    let clone = rig.ctx.clone();

    let _ = clone.emit(change());
    assert_eq!(told.get(), 1, "a clone shares the watchers");
    rig.ctx.say(
        Level::Failure,
        TextRef::new(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED),
    );
    assert_eq!(told.get(), 2);
    assert!(rig.ctx.toast().is_some());
    rig.ctx.expire_toast();
    assert_eq!(told.get(), 3);
    assert!(clone.toast().is_none(), "the toast went from every clone");
}

/// The window session is the core's own ([`WindowSession`], once held by `preferences::widgets`
/// under another name): it keeps the state of one window, so every clone of it is the same
/// window and reports to the same notices and the same width.
#[test]
fn every_clone_of_the_window_session_is_the_same_window() {
    let rig = rig_with_saved_toast();
    let clone = rig.ctx.clone();
    let breakpoint = WindowSpec::PREFERENCES.compact_width();
    clone.set_window_width(breakpoint + 1);
    assert!(
        !rig.ctx.is_window_narrow(),
        "the width one clone reports is the window's"
    );
    clone.set_window_width(breakpoint);
    assert!(rig.ctx.is_window_narrow(), "at the breakpoint");
}

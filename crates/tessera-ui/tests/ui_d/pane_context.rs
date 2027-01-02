// SPDX-License-Identifier: GPL-3.0-or-later
//! Failure-band actions driven through the same controller as a provider.
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::window_controller::{WindowCommand, WindowController, WindowInput};
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, SessionTerms};
use tessera_ui::toolkit::id::{NodeId, Surface};

fn change() -> PreferencesChange {
    PreferencesChange::SetHudDuration(3000)
}

fn refused(error: ChangeFailure) -> (WindowController, Rc<Localizer>) {
    let id = NodeId::root(Surface::Preferences).child("window");
    let locale = Rc::new(Localizer::with_locale("en"));
    let mut window = WindowController::new(
        NoticesState::new(id.clone(), id.child("content"), true, true),
        SessionTerms::default(),
        Rc::clone(&locale),
    );
    let mut host = Vec::new();
    window.handle(WindowInput::Open { page: None }, &mut host);
    window.handle(WindowInput::Submit(change()), &mut host);
    window.handle(WindowInput::ChangeAnswered(change(), Err(error)), &mut host);
    assert!(host.contains(&WindowCommand::Submit(change())));
    assert!(host.contains(&WindowCommand::Render));
    (window, locale)
}

fn action(window: &WindowController, locale: &Localizer, label: &str) -> NodeId {
    let band = window.notices().band().unwrap();
    let button = band.children.last().unwrap();
    assert_eq!(
        button.text.as_ref().unwrap().resolve(locale),
        locale.text(label)
    );
    button.id.clone()
}

#[test]
fn a_refusal_retries_only_on_press_and_clears_when_saved() {
    let (mut window, locale) = refused(ChangeFailure::Rejected("too long".into()));
    let button = action(&window, &locale, "ui-feedback-retry");
    let band = window.notices().band().unwrap();
    assert!(
        band.children
            .iter()
            .flat_map(|part| &part.children)
            .filter_map(|line| line.text.as_ref())
            .any(|text| text.resolve(&locale).contains("too long"))
    );
    let mut host = Vec::new();
    window.handle(
        WindowInput::Edit(
            NodeId::root(Surface::Preferences).child("window"),
            Edit::Press,
        ),
        &mut host,
    );
    window.handle(
        WindowInput::Edit(button.clone(), Edit::Toggle(true)),
        &mut host,
    );
    assert!(!host.contains(&WindowCommand::Submit(change())));
    window.handle(WindowInput::Edit(button, Edit::Press), &mut host);
    assert!(host.contains(&WindowCommand::Submit(change())));
    window.handle(WindowInput::ChangeAnswered(change(), Ok(())), &mut host);
    assert!(window.notices().band().is_none());
    assert_eq!(
        window.notices().announcement().unwrap().resolve(&locale),
        locale.text("ui-feedback-retry-saved")
    );
}

#[test]
fn a_write_failure_keeps_its_lines_until_a_retry_succeeds() {
    let failure = || ChangeFailure::NotSaved {
        message: "backend failure".into(),
        detail: "EACCES".into(),
    };
    let (mut window, locale) = refused(failure());
    for answer in [Err(failure()), Ok(())] {
        let band = window.notices().band().unwrap();
        let lines: Vec<_> = band
            .children
            .iter()
            .flat_map(|part| &part.children)
            .filter_map(|line| line.text.as_ref())
            .map(|text| text.resolve(&locale))
            .collect();
        assert_eq!(
            lines,
            [
                "backend failure".to_owned(),
                locale.text("ui-feedback-not-saved-detail-hint")
            ]
        );
        let button = action(&window, &locale, "ui-feedback-retry");
        let mut host = Vec::new();
        window.handle(WindowInput::Edit(button, Edit::Press), &mut host);
        assert!(host.contains(&WindowCommand::Submit(change())));
        let failed = answer.is_err();
        window.handle(WindowInput::ChangeAnswered(change(), answer), &mut host);
        if failed {
            assert_eq!(
                window.notices().announcement().unwrap().resolve(&locale),
                locale.text("ui-feedback-retry-failed")
            );
        }
    }
    assert!(window.notices().band().is_none());
}

#[test]
fn a_permission_refusal_asks_for_the_permission_without_leaving_the_page() {
    let (mut window, locale) = refused(ChangeFailure::NeedsPermission("Needs access.".into()));
    window.set_permission_listed(true);
    let button = action(&window, &locale, "ui-feedback-open-permissions");
    let mut host = Vec::new();
    window.handle(WindowInput::Edit(button, Edit::Press), &mut host);
    assert_eq!(
        host,
        [WindowCommand::AskPermission],
        "one press asks, and the page shown stays"
    );
}

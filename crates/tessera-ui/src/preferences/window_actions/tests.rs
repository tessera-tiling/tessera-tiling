// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_failed_save_answers_without_refresh_or_language_action() {
    let change = PreferencesChange::SetLanguage(None);
    let refused = ChangeFailure::Rejected("Language could not be saved".into());
    let mut events = Vec::new();
    assert!(!report_change(
        change.clone(),
        Err(refused.clone()),
        |event| events.push(event)
    ));
    assert!(
        matches!(events.as_slice(), [WindowInput::ChangeAnswered(sent, Err(reason))] if sent == &change && reason == &refused)
    );
    let mut action = None;
    assert_eq!(
        save_with_language_action(
            change.clone(),
            |_| Err(refused.clone()),
            |name| action = Some(name)
        ),
        Err(refused)
    );
    assert_eq!(action, None);
    assert_eq!(
        save_with_language_action(change, |_| Ok(()), |name| action = Some(name)),
        Ok(())
    );
    assert_eq!(action, Some("preferences-language-chosen"));
}

#[test]
fn a_saved_change_answers_before_refreshing_the_model() {
    let change = PreferencesChange::SetLanguage(None);
    let mut events = Vec::new();
    assert!(report_change(change.clone(), Ok(()), |event| events.push(event)));
    assert!(
        matches!(events.as_slice(), [WindowInput::ChangeAnswered(sent, Ok(())), WindowInput::ModelChanged] if sent == &change)
    );
}

#[test]
fn a_login_item_launch_keeps_the_window_closed() {
    assert!(!launch_activates(true));
    assert!(launch_activates(false));
}

#[test]
fn a_hidden_window_hides_on_close_and_a_reactor_tray_lets_it_go() {
    assert_eq!(WindowAnchor::HiddenWindow.on_close(), WindowClose::Hide);
    assert_eq!(WindowAnchor::ReactorTray.on_close(), WindowClose::Destroy);
}

#[test]
fn a_refused_url_reports_the_failure_before_refreshing() {
    use std::cell::RefCell;
    let got = RefCell::new(Vec::new());
    report_open_target(
        Err(crate::OpenError::NotDirectory),
        |level, text| {
            assert_eq!(level, Level::Failure);
            let en = tessera_i18n::Localizer::with_locale("en");
            assert!(text.resolve(&en).contains("error-ui-folder-not-directory"));
            got.borrow_mut().push("failure");
        },
        |input| {
            assert!(matches!(input, WindowInput::ModelChanged));
            got.borrow_mut().push("refresh");
        },
    );
    assert_eq!(*got.borrow(), ["failure", "refresh"]);
}

#[test]
fn a_followed_page_refreshes_on_a_changed_fact_or_a_deadline() {
    let en = tessera_i18n::Localizer::with_locale("en");
    let mut general = super::super::PreferencesModel::new(&en).general;
    let before = ListenerFacts::read(&general);
    assert!(before.refresh_from(before, || false).is_none());
    assert!(before.refresh_from(before, || true).is_some());
    general.agent_revision += 1;
    let after = ListenerFacts::read(&general);
    assert!(
        after
            .refresh_from(before, || panic!("a changed fact already needs refresh"))
            .unwrap()
            .announcement
            .is_none()
    );
}

#[test]
fn a_press_or_toggle_revisits_its_control_but_typing_does_not() {
    use crate::toolkit::id::Surface;
    let node = NodeId::root(Surface::Preferences).child("control");
    for input in [Edit::Press, Edit::Toggle(false)] {
        assert_eq!(
            control_to_refresh(&WindowInput::Edit(node.clone(), input)),
            Some(&node)
        );
    }
    assert_eq!(
        control_to_refresh(&WindowInput::Edit(node, Edit::Text("draft".into()))),
        None
    );
}

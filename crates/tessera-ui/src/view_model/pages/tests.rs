// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit tests of the About and diagnostics state.

use super::about::*;
use super::diagnostics::*;
use crate::preferences::PreferencesModel;
use crate::preferences::SessionKind;
use std::rc::Rc;
use tessera_i18n::Localizer;

fn model() -> (PreferencesModel, Rc<Localizer>) {
    let localizer = Rc::new(Localizer::with_locale("en"));
    (PreferencesModel::new(&localizer), localizer)
}

#[test]
fn shortcut_warning_link_only_appears_for_conflicts() {
    let (mut model, localizer) = model();
    assert_eq!(
        DiagnosticsState::new(model.clone(), Rc::clone(&localizer)).shortcuts_link(),
        None
    );
    model
        .shortcuts
        .collisions
        .push(crate::preferences::ShortcutCollisionRow {
            command: crate::preferences::ShortcutAction::ALL[0]
                .action_id()
                .into(),
            accelerator: "<Alt>space".into(),
            owner: "other".into(),
        });
    assert_eq!(
        DiagnosticsState::new(model, localizer).shortcuts_link(),
        Some(crate::SectionId::Shortcuts)
    );
}

#[test]
fn about_copy_states_the_exact_toolkit_version_the_tag_does_not() {
    let (mut model, localizer) = model();
    model.about.ui_provider = "Qt 6 · Kirigami".into();
    model.about.toolkit_version = "Qt 6.12.0".into();
    let state = AboutState::new(model, Rc::clone(&localizer));
    assert_eq!(state.fact(AboutField::Interface), "Qt 6 · Kirigami");
    let line = format!("{}: Qt 6.12.0", localizer.text("ui-label-about-interface"));
    assert!(state.copy_text().contains(&line));
}

#[test]
fn about_copies_only_the_facts_the_session_reported() {
    let (mut model, localizer) = model();
    let session = SessionKind::MacosAqua { major: 27 };
    model.about.session = session.clone();
    let copied = AboutState::new(model, Rc::clone(&localizer)).copy_text();
    assert!(copied.starts_with("Tessera "));
    assert!(copied.contains(&format!(
        "{}: {}",
        localizer.text("ui-label-about-session"),
        session.text(&localizer)
    )));
    assert!(!copied.contains(&localizer.text("ui-label-about-interface")));
}

#[test]
fn about_copy_text_is_labeled_in_the_page_language() {
    for locale in ["fr", "ja"] {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let mut model = PreferencesModel::new(&localizer);
        model.about.session = SessionKind::MacosAqua { major: 27 };
        let copied = AboutState::new(model, Rc::clone(&localizer)).copy_text();
        for id in ["ui-label-about-license", "ui-label-about-session"] {
            assert!(
                copied.contains(&format!("{}: ", localizer.text(id))),
                "{locale}: {copied}"
            );
        }
        assert!(
            !copied.contains("License: ") && !copied.contains("Environment"),
            "{locale}"
        );
    }
}

#[test]
fn a_text_splits_at_its_first_sentence_in_every_script() {
    assert_eq!(
        split_sentence("3 area rules have no effect. Check the monitors. Then save."),
        (
            "3 area rules have no effect",
            Some("Check the monitors. Then save.")
        )
    );
    assert_eq!(split_sentence("一。二"), ("一", Some("二")));
    assert_eq!(split_sentence("一。"), ("一。", None));
    assert_eq!(split_sentence("One sentence."), ("One sentence.", None));
}

#[test]
fn the_license_note_carries_the_license_and_the_copyright_line() {
    let (model, localizer) = model();
    let about = AboutState::new(model, localizer);
    assert!(about.license_note().starts_with(about.license()));
    assert!(about.license_note().contains(&copyright_line().unwrap()));
}

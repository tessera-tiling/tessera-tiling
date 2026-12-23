// SPDX-License-Identifier: GPL-3.0-or-later
//! "Saved." on the Windows window is the core's toast for every page that writes a preference,
//! Areas included. The window feeds `NoticesState` with `saved_toast = true`, and every page
//! change reaches it through `Env::change`; these tests pin what the notices then say.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{PreferencesChange, PreferencesModel, SessionTerms};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};

fn notices() -> NoticesState {
    let window = NodeId::root(Surface::Preferences);
    NoticesState::new(window.clone(), window.child("content"), true, false)
}

fn areas_change(localizer: &Localizer, layout: LayoutId) -> PreferencesChange {
    PreferencesChange::card_layout(&PreferencesModel::new(localizer), 1, None, layout)
}

#[test]
fn an_areas_change_floats_saved_in_the_page_language_without_undo() {
    for (locale, saved) in [("en", "Saved."), ("ja", "保存しました。")] {
        let localizer = Localizer::with_locale(locale);
        let mut notices = notices();
        notices.record(
            &areas_change(&localizer, LayoutId::Tall),
            &Ok(()),
            SessionTerms::default(),
        );
        let toast = notices
            .toast()
            .expect("a saved Areas change floats a toast");
        assert_eq!(toast.kind, NodeKind::Toast);
        assert_eq!(toast.text.as_ref().unwrap().resolve(&localizer), saved);
        assert!(toast.children.is_empty(), "{locale}: nothing to undo");
    }
}

#[test]
fn a_new_toast_replaces_the_old_one_and_expiry_leaves_nothing() {
    let localizer = Localizer::with_locale("ja");
    let mut notices = notices();
    notices.record(
        &areas_change(&localizer, LayoutId::Tall),
        &Ok(()),
        SessionTerms::default(),
    );
    let first = notices.toast().expect("first toast").id;
    notices.record(
        &areas_change(&localizer, LayoutId::TwoPane),
        &Ok(()),
        SessionTerms::default(),
    );
    let second = notices.toast().expect("second toast").id;
    assert_ne!(
        first, second,
        "a fresh toast has its own key, so no text survives under the old one"
    );
    notices.expire();
    assert!(notices.toast().is_none());
}

#[test]
fn undo_key_belongs_to_the_sidebar_but_never_an_editor_or_recorder() {
    use tessera_ui_windows::preferences::window::settings_undo;
    assert!(settings_undo(0x5a, true, false, false));
    for (editor, recording) in [(true, false), (false, true), (true, true)] {
        assert!(!settings_undo(0x5a, true, editor, recording));
    }
    assert!(!settings_undo(0x5a, false, false, false));
    assert!(!settings_undo(0x59, true, false, false));
}

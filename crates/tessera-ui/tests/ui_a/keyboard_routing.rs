// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::{ModifierNames, edit::Edit};
use tessera_ui::toolkit::{
    component::{NodeKind, Symbol, TextRef},
    event::routing::*,
    id::{NodeId, Surface},
};

#[test]
fn undo_leaves_the_chord_with_an_editor_recorder_or_question() {
    assert!(routes_undo(true, false, false, false));
    assert!(!routes_undo(false, false, false, false));
    assert!(!routes_undo(true, true, false, false));
    assert!(!routes_undo(true, false, true, false));
    assert!(!routes_undo(true, false, false, true));
    assert!(!undo_from_entries(&[false, true]));
    assert!(!undo_from_entries(&[true, false]));
    assert!(undo_from_entries(&[false, false]));
    assert!(undo_from_entries(&[]));
}

#[test]
fn up_goes_back_in_a_list_and_raises_a_number() {
    assert!(vertical_goes_back(true, false));
    assert!(!vertical_goes_back(false, false));
    assert!(!vertical_goes_back(true, true));
    assert!(vertical_goes_back(false, true));
}

#[test]
fn action_menus_open_wrap_confirm_and_consume_only_escape() {
    let mut marked = None;
    assert_eq!(menu_key(&mut marked, 3, true, false), None);
    assert_eq!(marked, Some(0));
    assert_eq!(menu_key(&mut marked, 3, false, true), None);
    assert_eq!(marked, Some(2));
    assert_eq!(menu_key(&mut marked, 3, true, false), Some(2));
    assert_eq!(marked, None);
    assert_eq!(menu_dismissal(MenuInput::Escape), MenuDismissal::First);
    for event in [
        MenuInput::IgnoredPress,
        MenuInput::Blur,
        MenuInput::Release,
        MenuInput::Control,
        MenuInput::Drag,
    ] {
        assert_eq!(menu_dismissal(event), MenuDismissal::Window);
    }
    assert_eq!(menu_dismissal(MenuInput::Other), MenuDismissal::Keep);
    assert_eq!(arrow_choice(Some(0), 3, true), Some(2));
    assert_eq!(arrow_choice(Some(2), 3, false), Some(0));
    assert_eq!(arrow_choice(None, 3, false), None);
    assert_eq!(arrow_choice(Some(3), 3, false), None);
}

#[test]
fn sidebar_tab_stop_prefers_focused_then_open_then_first() {
    let tabs = [("first", false), ("open", true), ("focused", false)];
    assert_eq!(sidebar_stop(tabs, Some("focused")), Some("focused"));
    assert_eq!(sidebar_stop(tabs, Some("outside")), Some("open"));
    assert_eq!(
        sidebar_stop([("first", false), ("other", false)], None),
        Some("first")
    );
    assert_eq!(sidebar_stop::<&str>([], None), None);
}

#[test]
fn activation_edits_target_the_radio_option_or_popup_as_declared() {
    assert_eq!(Activation::Button.input(), PressEdit::Press);
    assert_eq!(Activation::Switch(true).input(), PressEdit::Toggle(false));
    assert_eq!(Activation::Switch(false).input(), PressEdit::Toggle(true));
    assert_eq!(Activation::Radio.input(), PressEdit::Toggle(true));
    assert_eq!(button_edit(NodeKind::ShortcutRecorder), Edit::Toggle(true));
    assert_eq!(button_edit(NodeKind::Button), Edit::Press);
    assert_eq!(checked_edit(NodeKind::Chip), Edit::Press);
    assert_eq!(checked_edit(NodeKind::Radio), Edit::Toggle(true));
    let page = NodeId::root(Surface::Preferences);
    let (radio, popup) = (page.child("radio"), page.child("popup"));
    assert_eq!(
        option_edit(true, Some(&radio), None, 2),
        Some((radio.clone(), Edit::Toggle(true)))
    );
    assert_eq!(
        option_edit(false, None, Some(&popup), 2),
        Some((popup.clone(), Edit::Choice(2)))
    );
    assert_eq!(option_edit(true, None, Some(&popup), 2), None);
}

#[test]
fn link_and_recorder_copy_follow_their_semantic_values() {
    assert!(settings_action_link(true, None, NodeKind::Button));
    assert!(settings_action_link(
        false,
        Some(Symbol::Disclosure),
        NodeKind::Button
    ));
    assert!(settings_action_link(false, None, NodeKind::Link));
    assert!(!settings_action_link(false, None, NodeKind::Button));
    assert!(!closes_after_escape(true));
    assert!(closes_after_escape(false));
    let english = tessera_i18n::Localizer::with_locale("en");
    let text = tessera_ui::preferences::pages::recorder::modifier_hint(ModifierNames::Super);
    assert_eq!(
        recorder_text(&text, &english, ModifierNames::Win),
        "Include Ctrl, Alt or Win in the combination."
    );
    let unrelated = TextRef::verbatim("Super Super");
    assert_eq!(
        recorder_text(&unrelated, &english, ModifierNames::Win),
        unrelated.resolve(&english)
    );
}

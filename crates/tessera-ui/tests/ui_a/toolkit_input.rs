// SPDX-License-Identifier: GPL-3.0-or-later
//! What a peer reports when the user acts on a control: the raw input of a node of a real
//! page becomes the same preference change the GTK window sends for that row, and an input
//! that does not fit the node becomes nothing.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::NotificationStyle;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::rows::rows;
use tessera_ui::toolkit::component::{NodeKind, NodeState, TreeNode};
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::input::control_change;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::PreferencesDraft;

/// A profile whose single choice is a radio group up to `FEW` options.
struct Few<const FEW: usize>;

impl<const FEW: usize> Profile for Few<FEW> {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = FEW;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

type Radios = Few<{ usize::MAX }>;

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn localizer() -> Localizer {
    Localizer::with_locale("en")
}

/// Every node of the rows of `section`, depth first.
fn nodes(draft: &PreferencesDraft, section: SectionId) -> Vec<TreeNode> {
    let page = draft
        .pages(&localizer())
        .into_iter()
        .find(|page| page.section == section)
        .unwrap_or_else(|| panic!("{section:?} is offered"));
    let mut pending = rows::<Radios>(&content(), &page).expect("the page has catalog titles");
    let mut all = Vec::new();
    while let Some(node) = pending.pop() {
        pending.extend(node.children.iter().cloned());
        all.push(node);
    }
    all
}

/// The node of `section` whose id names `control` and ends with `leaf`.
fn node(draft: &PreferencesDraft, section: SectionId, control: &str, leaf: &str) -> TreeNode {
    nodes(draft, section)
        .into_iter()
        .find(|node| {
            let id = node.id.to_string();
            node.id.key("row") == Some(control) && id.ends_with(leaf)
        })
        .unwrap_or_else(|| panic!("{section:?} has {control} {leaf}"))
}

fn change(draft: &PreferencesDraft, node: &TreeNode, input: Edit) -> Option<PreferencesChange> {
    control_change(node, input, &draft.model.preferences, &localizer())
        .map(|change| change.expect("the input is valid"))
}

#[test]
fn a_switch_turned_on_sends_its_preference() {
    let draft = PreferencesDraft::for_locale("en");
    let switch = node(
        &draft,
        SectionId::Mouse,
        "general.focus-follows-mouse",
        "/control",
    );
    assert_eq!(switch.kind, NodeKind::Switch);
    assert_eq!(
        change(&draft, &switch, Edit::Toggle(true)),
        Some(PreferencesChange::SetFocusFollowsMouse(true))
    );
    assert_eq!(change(&draft, &switch, Edit::Number(1)), None);
}

#[test]
fn a_radio_checked_sends_the_option_it_stands_for() {
    let draft = PreferencesDraft::for_locale("en");
    let radio = node(
        &draft,
        SectionId::Application,
        "application.notification-style",
        "option:ui-notification-style-hud/radio",
    );
    assert_eq!(radio.kind, NodeKind::Radio);
    assert_eq!(
        change(&draft, &radio, Edit::Toggle(true)),
        Some(PreferencesChange::SetNotificationStyle(
            NotificationStyle::Hud
        ))
    );
    // A radio is unchecked only by checking another one: that is not a choice.
    assert_eq!(change(&draft, &radio, Edit::Toggle(false)), None);
}

#[test]
fn a_radio_key_is_independent_of_the_localized_label() {
    let draft = PreferencesDraft::for_locale("en");
    let radio = node(
        &draft,
        SectionId::Application,
        "application.notification-style",
        "option:ui-notification-style-hud/radio",
    );
    let localizer = Localizer::with_locale("pt-BR");
    assert_eq!(
        control_change(
            &radio,
            Edit::Toggle(true),
            &draft.model.preferences,
            &localizer
        ),
        Some(Ok(PreferencesChange::SetNotificationStyle(
            NotificationStyle::Hud
        )))
    );
}

#[test]
fn a_choice_sends_the_option_at_the_index_and_nothing_past_its_options() {
    let draft = PreferencesDraft::for_locale("en");
    let choice = node(&draft, SectionId::Layouts, "tiling.layout", "/control");
    assert_eq!(choice.kind, NodeKind::Choice);
    assert_eq!(
        change(&draft, &choice, Edit::Choice(1)),
        Some(PreferencesChange::SelectLayout(LayoutId::ALL[1]))
    );
    assert_eq!(change(&draft, &choice, Edit::Choice(99)), None);
}

#[test]
fn the_resize_step_reads_its_typed_text_as_whole_percents_and_ignores_a_toggle() {
    let draft = PreferencesDraft::for_locale("en");
    let field = node(
        &draft,
        SectionId::Layouts,
        "layouts.resize-interval",
        "/control",
    );
    assert_eq!(field.kind, NodeKind::Number);
    assert_eq!(
        change(&draft, &field, Edit::Text("10".to_owned())),
        Some(PreferencesChange::SetWindowResizeStep(10.0))
    );
    assert_eq!(
        change(&draft, &field, Edit::Number(12)),
        Some(PreferencesChange::SetWindowResizeStep(12.0))
    );
    assert_eq!(change(&draft, &field, Edit::Toggle(true)), None);
}

#[test]
fn a_text_field_sends_its_text_as_the_entry_does() {
    let draft = PreferencesDraft::for_locale("en");
    let entry = node(
        &draft,
        SectionId::Layouts,
        "layouts.resize-interval",
        "/control",
    );
    let field = TreeNode::new(entry.id.clone(), NodeKind::TextField);

    assert_eq!(
        change(&draft, &field, Edit::Text("10".to_owned())),
        Some(PreferencesChange::SetWindowResizeStep(10.0)),
        "a text field reports every change, not only the committed one"
    );
    assert_eq!(change(&draft, &field, Edit::Toggle(true)), None);
}

#[test]
fn a_number_sends_its_value() {
    let draft = PreferencesDraft::for_locale("en");
    let number = node(&draft, SectionId::Layouts, "layouts.min-width", "/control");
    assert_eq!(number.kind, NodeKind::Number);
    assert_eq!(
        change(&draft, &number, Edit::Number(400)),
        Some(PreferencesChange::SetWindowMinimumWidth(400))
    );
}

#[test]
fn a_number_node_accepts_the_text_of_its_box() {
    let draft = PreferencesDraft::for_locale("en");
    let number = node(&draft, SectionId::Layouts, "layouts.min-width", "/control");
    assert_eq!(
        change(&draft, &number, Edit::Text(" 400 ".to_owned())),
        change(&draft, &number, Edit::Number(400))
    );
}

fn refusal(draft: &PreferencesDraft, node: &TreeNode, input: Edit) -> Option<&'static str> {
    control_change(node, input, &draft.model.preferences, &localizer())
        .and_then(Result::err)
        .map(|error| error.message.as_str())
}

#[test]
fn a_number_node_refuses_a_text_that_is_not_a_number() {
    let draft = PreferencesDraft::for_locale("en");
    let width = node(&draft, SectionId::Layouts, "layouts.min-width", "/control");
    assert_eq!(
        refusal(&draft, &width, Edit::Text("abc".to_owned())),
        Some("error-ui-preference-number")
    );
    let mut margins = PreferencesDraft::for_locale("en");
    margins.model.preferences.general.window_margins = true;
    let gap = node(&margins, SectionId::Spacing, "tiling.gap", "/control");
    assert_eq!(
        refusal(&margins, &gap, Edit::Text("-1".to_owned())),
        Some("error-ui-margin-invalid")
    );
}

#[test]
fn a_number_node_refuses_a_value_out_of_range() {
    let draft = PreferencesDraft::for_locale("en");
    let width = node(&draft, SectionId::Layouts, "layouts.min-width", "/control");
    let NodeState::Number(range) = &width.state else {
        panic!("the minimum width has a range");
    };
    for input in [
        Edit::Number(range.high + 1),
        Edit::Text((range.high + 1).to_string()),
    ] {
        assert_eq!(
            refusal(&draft, &width, input),
            Some("error-ui-preference-number")
        );
    }
    assert!(change(&draft, &width, Edit::Number(range.high)).is_some());
}

#[test]
fn a_disabled_control_sends_nothing() {
    let draft = PreferencesDraft::for_locale("en");
    let switch = node(
        &draft,
        SectionId::Mouse,
        "general.focus-follows-mouse",
        "/control",
    )
    .with_enabled(false);
    assert_eq!(change(&draft, &switch, Edit::Toggle(true)), None);
}

#[test]
fn a_peer_reports_raw_input_through_the_sink_it_was_given() {
    let heard = Rc::new(RefCell::new(Vec::new()));
    let sink: EventSink = {
        let heard = Rc::clone(&heard);
        Rc::new(move |event| heard.borrow_mut().push(event))
    };
    let id = content().keyed("row", "layouts.min-width").child("control");
    sink(UiEvent::Control {
        node: id.clone(),
        input: Edit::Number(400),
    });
    assert_eq!(
        *heard.borrow(),
        [UiEvent::Control {
            node: id,
            input: Edit::Number(400),
        }]
    );
}

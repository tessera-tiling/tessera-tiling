// SPDX-License-Identifier: GPL-3.0-or-later
//! A change the session could not write still moves the page: the draft keeps the value the
//! reader chose, so the rows that depend on it follow it, and the failure is still reported.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::{ChangeFailure, PreferencesModel};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

use tessera_ui_test_support::test_support::session::Rig;
struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn not_saved() -> ChangeFailure {
    ChangeFailure::NotSaved {
        message: "disk full".to_owned(),
        detail: "no space left".to_owned(),
    }
}

/// The Spacing page over a session that answers every change with `answer` and whose saved
/// model never changes.
fn appearance_state(answer: Result<(), ChangeFailure>) -> Rig<SettingsState<Plain>> {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.window_margins = false;
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model;
    let saved = PreferencesDraft::from_model(ui);
    let page = SettingsState::<Plain>::new(
        content(),
        SectionId::Spacing,
        Rc::new(localizer),
        Box::new(move || saved.clone()),
    )
    .expect("the page builds");
    Rig::new(page, move |_| answer.clone())
}

fn control(state: &SettingsState<Plain>, id: ControlId, kind: NodeKind) -> (NodeId, bool) {
    let node = state
        .tree()
        .nodes()
        .find(|node| node.kind == kind && node.id.key("row") == Some(id.id()))
        .unwrap_or_else(|| panic!("the page has a {kind:?} for {}", id.id()));
    (node.id.clone(), node.enabled)
}

#[test]
fn a_change_that_was_not_saved_keeps_the_value_in_the_draft() {
    let mut state = appearance_state(Err(not_saved()));
    let (margins, _) = control(&state, ControlId::OuterMargins, NodeKind::Switch);
    let (_, open) = control(&state, ControlId::SmartMargins, NodeKind::Switch);
    assert!(!open, "the smart switch starts off with the margins off");

    let effects = state.on_event(&margins, Edit::Toggle(true));

    assert_eq!(state.refusals(), [not_saved()]);
    assert!(!effects.iter().any(|effect| matches!(
        effect,
        tessera_ui::preferences::pages::driver::PageEffect::RefreshControl(_)
    )));
    let (_, open) = control(&state, ControlId::SmartMargins, NodeKind::Switch);
    assert!(open, "the row that depends on the margins opens with them");
}

#[test]
fn a_change_the_session_refused_leaves_the_draft_as_it_was() {
    let failure = ChangeFailure::Rejected("no".to_owned());
    let mut state = appearance_state(Err(failure.clone()));
    let (margins, _) = control(&state, ControlId::OuterMargins, NodeKind::Switch);

    let effects = state.on_event(&margins, Edit::Toggle(true));

    assert_eq!(state.refusals(), [failure]);
    assert!(effects.iter().any(|effect| matches!(
        effect,
        tessera_ui::preferences::pages::driver::PageEffect::RefreshControl(node) if node == &margins
    )));
    let (_, open) = control(&state, ControlId::SmartMargins, NodeKind::Switch);
    assert!(!open, "a refused value moves nothing");
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The bands about a custom layout, the shortcuts and start at login have a title above their
//! text (`banner()` and `.banner strong` of the prototype).

use std::rc::Rc;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::autostart::{AutostartError, AutostartState};
use tessera_ui::extension::Feature;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::{layouts, shortcuts};
use tessera_ui::preferences::sections::describe_command_shortcuts;
use tessera_ui::preferences::{
    CustomLayoutRow, CustomLayoutStatus, CycleState, PreferencesModel, ShortcutRegistration,
};
use tessera_ui::toolkit::component::{HeadingLevel, NodeKind, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, ShortcutsState, UiModel};

struct Kinds;

impl Profile for Kinds {
    type Role = NodeKind;

    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences).child("content")
}

fn band(page: &TreeNode, key: &str) -> TreeNode {
    fn find<'a>(node: &'a TreeNode, key: &str) -> Option<&'a TreeNode> {
        if node.kind == NodeKind::Banner && node.id.key("banner") == Some(key) {
            return Some(node);
        }
        node.children.iter().find_map(|child| find(child, key))
    }
    find(page, key)
        .unwrap_or_else(|| panic!("the page has no band {key}"))
        .clone()
}

fn custom_layout_band() -> TreeNode {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = [Feature::CUSTOM_LAYOUTS].into_iter().collect();
    model.layouts.custom_layouts = ["one", "two"]
        .map(|id| CustomLayoutRow {
            id: id.to_owned(),
            name: id.to_owned(),
            status: CustomLayoutStatus::Fails("SyntaxError".to_owned()),
        })
        .into();
    let cycle = CycleState::new(&model, &localizer);
    let page = layouts::page(
        &content(),
        &cycle,
        &model,
        &layouts::Refusals::default(),
        Vec::new(),
    );
    band(&page, "custom-layout-error")
}

fn shortcuts_band(registration: ShortcutRegistration, key: &str) -> TreeNode {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.shortcuts.registration = registration;
    let rows = describe_command_shortcuts(&localizer, &model);
    let page = shortcuts::page(&content(), &model, &rows, &ShortcutsState::default());
    band(&page, key)
}

fn start_at_login_band() -> TreeNode {
    let mut ui = UiModel::for_locale("en");
    ui.preferences.application.autostart = AutostartState::Unavailable {
        reason: AutostartError::ApprovalRequired,
    };
    let draft = PreferencesDraft::from_model(ui);
    let state = SettingsState::<Kinds>::new(
        content(),
        SectionId::Application,
        Rc::new(Localizer::with_locale("en")),
        Box::new(move || draft.clone()),
    )
    .expect("the page builds");
    band(state.tree().root(), "autostart-approval")
}

fn assert_titled(band: &TreeNode, title_id: &str, details: usize) {
    let lines = &band.children[0].children;
    assert_eq!(lines.len(), 1 + details, "{title_id}");
    assert_eq!(
        lines[0].text.as_ref().map(|text| text.id.as_str()),
        Some(title_id)
    );
    assert_eq!(lines[0].heading, Some(HeadingLevel::Three), "{title_id}");
    let weights: Vec<Weight> = lines.iter().map(|line| line.layout.weight).collect();
    assert_eq!(weights[0], Weight::Semibold, "{title_id}");
    assert!(
        weights[1..].iter().all(|weight| *weight == Weight::Regular),
        "{title_id}: {weights:?}"
    );
}

#[test]
fn a_failing_custom_layout_is_named_under_a_title() {
    assert_titled(&custom_layout_band(), "ui-layouts-custom-error-title", 2);
}

#[test]
fn shortcuts_that_are_not_registered_have_a_title() {
    let band = shortcuts_band(ShortcutRegistration::NotRegistered, "not-registered");
    assert_titled(&band, "ui-shortcuts-not-registered-title", 1);
}

/// The prototype has no band for a lost integration, so no title is made up for it.
#[test]
fn a_lost_integration_keeps_its_one_regular_line() {
    let band = shortcuts_band(
        ShortcutRegistration::Disconnected,
        "integration-disconnected",
    );
    let lines = &band.children[0].children;
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].layout.weight, Weight::Regular);
}

#[test]
fn start_at_login_that_waits_for_approval_has_a_title() {
    assert_titled(&start_at_login_band(), "ui-autostart-approval-title", 1);
}

/// A title is a short name: it ends without a full stop, and each language has its own.
#[test]
fn every_language_has_the_three_titles() {
    let english = Localizer::with_locale("en");
    for id in [
        "ui-layouts-custom-error-title",
        "ui-shortcuts-not-registered-title",
        "ui-autostart-approval-title",
    ] {
        for locale in shipped_locales() {
            let title = Localizer::with_locale(locale).text(id);
            assert_ne!(title, id, "{locale} lacks {id}");
            assert!(!title.ends_with(['.', '。']), "{locale}: {title}");
            assert!(
                locale == "en" || title != english.text(id),
                "{locale}: {id} is English"
            );
        }
    }
}

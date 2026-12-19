// SPDX-License-Identifier: GPL-3.0-or-later
//! Heading levels and the Warnings conflict count. The live UI Automation
//! rectangle check needs Windows 11 and is UNRUN on this host. Heading-level
//! numbers and the narrow picker's fill keys are checked in `peers`.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::about;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::{AboutState, PreferencesModel};
use tessera_ui::toolkit::component::{HeadingLevel, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};

#[test]
fn one_shortcut_conflict_sits_inside_the_warnings_group() {
    for locale in ["en", "pt-BR"] {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let mut model = PreferencesModel::new(&localizer);
        tessera_ui::preferences::capture::reference(&mut model);
        let page = content();
        let state = AboutState::new(model.clone(), Rc::clone(&localizer));
        let tree = Tree::new(about::page(&page, &state, &model)).expect("about page");
        let heading = tree
            .nodes()
            .find(|node| {
                node.heading == Some(HeadingLevel::Two)
                    && node
                        .text
                        .as_ref()
                        .is_some_and(|text| text.id == "ui-section-debug-problems")
            })
            .unwrap_or_else(|| panic!("{locale}: Warnings heading"));
        assert_eq!(heading.heading, Some(HeadingLevel::Two));
        assert!(
            tree.nodes()
                .any(|node| node.heading == Some(HeadingLevel::One)),
            "{locale}: page title"
        );
        let count = tree
            .nodes()
            .find(|node| {
                node.text
                    .as_ref()
                    .is_some_and(|text| text.id == "ui-debug-conflicts-count")
            })
            .unwrap_or_else(|| panic!("{locale}: conflict count"));
        let id = count.id.to_string();
        assert!(
            id.contains("warnings"),
            "{locale}: conflict count {id} is outside Warnings"
        );
    }
}

#[test]
fn every_new_control_has_a_name() {
    for locale in ["en", "pt-BR"] {
        let localizer = Rc::new(Localizer::with_locale(locale));
        let mut model = PreferencesModel::new(&localizer);
        tessera_ui::preferences::capture::reference(&mut model);
        let snapshot_model = model.clone();
        let shortcuts = ShortcutsPageState::new(
            content(),
            Rc::clone(&localizer),
            Box::new(move || snapshot_model.clone()),
        );
        let mut faults = Vec::new();
        for node in shortcuts.tree().nodes() {
            if !named_control(node) {
                continue;
            }
            let spoken = node
                .accessible_name
                .as_ref()
                .or(node.text.as_ref())
                .map(|text| text.resolve(&localizer))
                .unwrap_or_default();
            if spoken.trim().is_empty() || spoken.starts_with("ui-") {
                faults.push(format!("{locale} {}: {spoken:?}", node.id));
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn named_control(node: &TreeNode) -> bool {
    matches!(
        node.kind,
        NodeKind::Button
            | NodeKind::Choice
            | NodeKind::ShortcutRecorder
            | NodeKind::MenuButton
            | NodeKind::Switch
            | NodeKind::Entry
            | NodeKind::TextField
    )
}

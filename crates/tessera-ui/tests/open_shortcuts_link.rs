// SPDX-License-Identifier: GPL-3.0-or-later
//! The About conflicts button opens the Shortcuts section on its Conflicts tab.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::ShortcutCollisionRow;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::about::{Action, action_of};
use tessera_ui::preferences::pages::about_state::AboutPageState;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::toolkit::id::{NodeId, Surface};

/// The About warning names its way out: the conflicts button asks for the Shortcuts page,
/// and the press selects its Conflicts tab rather than only navigating.
#[test]
fn the_about_conflicts_button_opens_shortcuts_on_the_conflicts_tab() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: "swap-screen-cw".to_owned(),
        accelerator: "<Alt>space".to_owned(),
        owner: "the desktop".to_owned(),
    });
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let page = content.keyed("page", SectionId::About.id());
    let held = Rc::new(RefCell::new(model));
    let mut state = AboutPageState::new(
        content,
        Rc::new({
            let held = Rc::clone(&held);
            move || held.borrow().clone()
        }),
        Rc::clone(&localizer),
    );
    let button = state
        .tree()
        .nodes()
        .find(|node| action_of(&page, &node.id) == Some(Action::OpenShortcuts))
        .expect("the warning carries a way to the Shortcuts page")
        .id
        .clone();
    assert_eq!(
        state
            .handle_event(&button, Edit::Press)
            .expect("a bound control"),
        vec![PageEffect::ShowShortcutConflicts],
        "the press selects the Conflicts tab"
    );
}

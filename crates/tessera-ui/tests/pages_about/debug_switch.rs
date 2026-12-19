// SPDX-License-Identifier: GPL-3.0-or-later
//! The debug information switch of the About page sends its change.

use std::rc::Rc;

use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::about_state::AboutPageState;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::id::{NodeId, Surface};

#[test]
fn the_about_page_reports_the_change_of_its_debug_information_switch() {
    let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
    let parent = NodeId::root(Surface::Preferences).child("content");
    let model = PreferencesModel::new(&localizer);
    let mut about = AboutPageState::new(parent, Rc::new(move || model.clone()), localizer);
    let switch = about
        .tree()
        .nodes()
        .find(|node| {
            node.kind == NodeKind::Switch && node.anchor.as_deref() == Some("debug.show-info")
        })
        .map(|node| node.id.clone())
        .expect("the About page declares the debug information switch");

    assert_eq!(
        about.handle_event(&switch, Edit::Toggle(true)),
        vec![PageEffect::Submit(PreferencesChange::SetDebugLayoutInfo(
            true
        ))]
    );
}

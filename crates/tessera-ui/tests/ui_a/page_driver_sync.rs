// SPDX-License-Identifier: GPL-3.0-or-later
//! The page driver realizes and escapes across different page kinds.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::SectionId;
use tessera_ui::preferences::pages::about_state::AboutPageState;
use tessera_ui::preferences::pages::driver::{PageDriver, PageEffect};
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::toolkit::component::{NodeKind, Role};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::Placement;
use tessera_ui::view_model::PreferencesDraft;
use tessera_ui_test_support::test_support::RecordingFactory;

struct TestProfile;
impl Profile for TestProfile {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = Role;

    fn role(_kind: NodeKind) -> Self::Role {
        Role::Group
    }

    fn sidebar_role() -> Self::Role {
        Role::Navigation
    }
}

#[test]
fn page_driver_syncs_and_dispatches_across_pages() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let parent = NodeId::root(Surface::Preferences).child("content");
    let model = PreferencesModel::new(&localizer);
    let mut driver = PageDriver::new(
        RecordingFactory::default(),
        DrawnValues::DEFAULT,
        Rc::clone(&localizer),
    );

    let mut about = AboutPageState::new(
        parent.clone(),
        Rc::new(move || model.clone()),
        Rc::clone(&localizer),
    );
    driver
        .sync(&about, Placement::Containers)
        .expect("about page realizes");
    let effects = driver
        .escape(&mut about, Placement::Containers)
        .expect("escape");
    assert_eq!(effects, vec![PageEffect::PassEscape]);

    let draft = PreferencesDraft::for_locale("en");
    let mut settings = SettingsState::<TestProfile>::new(
        parent,
        SectionId::Session,
        localizer,
        Box::new(move || draft.clone()),
    )
    .expect("settings state");
    driver
        .sync(&settings, Placement::Containers)
        .expect("settings page realizes");
    let esc = driver
        .escape(&mut settings, Placement::Containers)
        .expect("settings escape");
    assert_eq!(esc, vec![PageEffect::PassEscape]);
}

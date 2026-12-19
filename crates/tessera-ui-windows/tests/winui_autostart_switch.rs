// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI Application page's "Start on login" switch: a `ToggleSwitch` that reads on in a
//! model nobody changed, and turning it off asks the session for `SetAutostart(false)`.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::driver::settle;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::toolkit::component::{NodeKind, NodeState};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::view_model::PreferencesDraft;
use tessera_ui_windows::WinUiProfile;

#[test]
fn the_winui_autostart_switch_is_on_by_default_and_turns_off() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let sent = Rc::new(RefCell::new(Vec::new()));
    let draft = PreferencesDraft::for_locale("en");
    let mut state = SettingsState::<WinUiProfile>::new(
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
        SectionId::Application,
        localizer,
        Box::new(move || draft.clone()),
    )
    .expect("the Application page builds");

    let switch = state
        .tree()
        .nodes()
        .find(|node| node.kind == NodeKind::Switch && node.id.to_string().contains("autostart"))
        .expect("the Application page has the autostart switch");
    assert_eq!(switch.state, NodeState::Checked(true), "on by default");
    let id = switch.id.clone();

    let effects = state
        .on_event(&id, Edit::Toggle(false))
        .expect("the event handles");
    settle(&mut state, effects, &|change: PreferencesChange| {
        sent.borrow_mut().push(change);
        Ok(())
    });
    assert_eq!(*sent.borrow(), [PreferencesChange::SetAutostart(false)]);
}

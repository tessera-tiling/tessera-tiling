// SPDX-License-Identifier: GPL-3.0-or-later
//! A GNOME session states the four environment tags, in its own words.

use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::{
    AboutField, AboutPaneModel, AboutState, SessionKind, WindowManagerId,
};

#[test]
fn a_gnome_session_states_its_four_environment_tags() {
    let localizer = Rc::new(Localizer::with_locale("pt-BR"));
    let mut model = PreferencesModel::new(&localizer);
    model.about = AboutPaneModel {
        ui_provider: "GTK 4 · libadwaita".into(),
        toolkit_version: String::new(),
        session: SessionKind::desktop(Some("GNOME"), Some("wayland")),
        window_manager: WindowManagerId::GnomeShell,
        language: localizer.text("language-name"),
    };
    let state = AboutState::new(model, Rc::clone(&localizer));

    let tags: Vec<String> = AboutField::ALL.map(|field| state.fact(field)).into();

    assert_eq!(
        tags,
        [
            "GTK 4 · libadwaita".to_owned(),
            "GNOME · Wayland".to_owned(),
            localizer.text("ui-about-gnome-shell-extension"),
            localizer.text("language-name"),
        ]
    );
}

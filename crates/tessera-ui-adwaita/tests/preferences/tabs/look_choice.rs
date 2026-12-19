// SPDX-License-Identifier: GPL-3.0-or-later
use super::support::{find_named, widgets_under};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;

/// The Appearance tab offers the choice of `ui-style`, and the window is drawn with the
/// look the caller injects, not with one read from the configuration.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_preferences_offer_a_look_choice_on_the_appearance_tab() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = crate::support::application("app.tesseratiling.test.appearance_look_choice");
        let mut stored = Settings::default();
        stored.preferences.ui_style = tessera_settings::UiStyle::new("adwaita");

        for (name, look) in crate::support::looks() {
            let mut model =
                PreferencesModel::from_config(stored.clone(), &crate::support::en_localizer());
            model.active_tab = tessera_ui::SectionId::Application;
            model.general.ui_styles = crate::support::offered_looks();
            let window = tessera_ui_gtk_toolkit::present_preferences(
                &app,
                look.as_ref(),
                &model,
                Rc::new(|_| {}),
            );
            assert!(
                find_named(window.upcast_ref(), "application.ui-style").is_some(),
                "{name}: the Appearance tab offers the ui-style choice"
            );
            assert!(
                find_named(window.upcast_ref(), "application.language").is_some(),
                "{name}: the Application tab is built"
            );
            assert_eq!(
                widgets_under(window.upcast_ref())
                    .iter()
                    .any(|widget| widget.type_().name() == "AdwPreferencesPage"),
                name != "gtk",
                "{name}: the window is drawn with the injected look"
            );
            window.destroy();
        }
    })
}

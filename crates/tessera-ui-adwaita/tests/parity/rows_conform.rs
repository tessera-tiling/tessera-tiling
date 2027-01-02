// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Adwaita profile against the shared rows-actions table.

use std::rc::Rc;

use tessera_ui::view_model::UiModel;
use tessera_ui_adwaita::AdwProfile;
use tessera_ui_test_support::conformance::{
    BuiltAnchors, operate_through_state, page_conditions, provider_rows_conform,
    state_built_anchors,
};

/// The provider's built controls: the anchors of the real control tree the Adwaita profile
/// builds for the model the tests drive.
struct Built<'a> {
    prefs: &'a tessera_ui::preferences::PreferencesModel,
    localizer: &'a Rc<tessera_i18n::Localizer>,
}
impl BuiltAnchors for Built<'_> {
    fn built_anchors(&self) -> Vec<String> {
        state_built_anchors::<AdwProfile>(self.prefs, self.localizer)
    }
}

/// The rows the Adwaita window leaves out beyond the conditions every page has, each with the
/// reason. Empty while the shared conditions name every gap.
const WINDOW_EXEMPTS: &[(&str, &str)] = &[];

#[test]
fn adwaita_rows_conform_to_the_shared_table() {
    let mut prefs = UiModel::for_locale("en").preferences;
    prefs.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    prefs.general.notification_style = tessera_settings::NotificationStyle::Hud;
    prefs.general.window_margins = true;
    let localizer = Rc::new(crate::support::en_localizer());
    let mut operate = operate_through_state::<AdwProfile>(&prefs, &localizer);
    // The rows the pages do not draw under the model the tests drive (the shared conditions)
    // and those the Adwaita window leaves out, with the code that drops each.
    let exempt: Vec<(&str, &str)> = page_conditions()
        .iter()
        .copied()
        .chain(WINDOW_EXEMPTS.iter().copied())
        .collect();
    provider_rows_conform(
        &localizer,
        &Built {
            prefs: &prefs,
            localizer: &localizer,
        },
        &exempt,
        &mut *operate,
    );
}

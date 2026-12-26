// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced profile against the shared rows-actions table.

use std::rc::Rc;

use tessera_ui::view_model::UiModel;
use tessera_ui_iced::IcedProfile;
use tessera_ui_test_support::conformance::{
    BuiltAnchors, operate_through_state, page_conditions, provider_rows_conform,
    state_built_anchors,
};

/// The provider's built controls: the anchors of the real control tree the iced profile
/// builds for the model the tests drive.
struct Built<'a> {
    prefs: &'a tessera_ui::preferences::PreferencesModel,
    localizer: &'a Rc<tessera_i18n::Localizer>,
}
impl BuiltAnchors for Built<'_> {
    fn built_anchors(&self) -> Vec<String> {
        state_built_anchors::<IcedProfile>(self.prefs, self.localizer)
    }
}

#[test]
fn iced_rows_conform_to_the_shared_table() {
    let mut prefs = UiModel::for_locale("en").preferences;
    prefs.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    prefs.general.notification_style = tessera_settings::NotificationStyle::Hud;
    prefs.general.window_margins = true;
    let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
    let mut operate = operate_through_state::<IcedProfile>(&prefs, &localizer);
    provider_rows_conform(
        &localizer,
        &Built {
            prefs: &prefs,
            localizer: &localizer,
        },
        page_conditions(),
        &mut *operate,
    );
}

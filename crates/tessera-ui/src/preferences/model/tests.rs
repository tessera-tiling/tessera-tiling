// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn placeholder_defaults_match_loaded_preferences() {
    let localizer = Localizer::with_locale("en");
    let placeholder = PreferencesModel::new(&localizer).general;
    let loaded = PreferencesModel::from_config(Settings::default(), &localizer).general;
    assert_eq!(
        placeholder.follow_space_thrown_windows,
        loaded.follow_space_thrown_windows
    );
    assert_eq!(placeholder.hud, loaded.hud);
    assert_eq!(
        tessera_core::model::Policy::default().follow_space_thrown_windows,
        loaded.follow_space_thrown_windows
    );
}

#[test]
fn model_keeps_the_reading_direction_of_its_localizer() {
    let right_to_left = tessera_i18n::TextDirection::Rtl;
    let localizer = Localizer::with_locale("en").with_text_direction(right_to_left);
    let model = PreferencesModel::new(&localizer);
    assert_eq!(model.localizer().text_direction(), right_to_left);
}

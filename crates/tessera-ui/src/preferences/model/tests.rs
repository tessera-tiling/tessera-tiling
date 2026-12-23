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

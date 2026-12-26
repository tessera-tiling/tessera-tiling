// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI model's placeholder defaults follow the configuration defaults, and a stored
//! preference the model cannot decode is reported rather than silently defaulted.

use tessera_i18n::Localizer;
use tessera_settings::{Settings, UndecodableSection};
use tessera_ui::PreferencesModel;

#[test]
fn an_undecodable_preference_is_reported() {
    let localizer = Localizer::with_locale("en");
    let config = Settings {
        undecodable: vec![UndecodableSection::Preferences],
        ..Settings::default()
    };

    let model = PreferencesModel::from_config(config, &localizer);

    let ids: Vec<_> = model
        .debug
        .config_decode_failures
        .iter()
        .map(|row| row.message_id.as_str())
        .collect();
    assert_eq!(ids, ["ui-debug-config-preferences-undecodable"]);

    let clean = PreferencesModel::from_config(Settings::default(), &localizer);
    assert!(clean.debug.config_decode_failures.is_empty());
}

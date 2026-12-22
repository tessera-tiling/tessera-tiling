// SPDX-License-Identifier: GPL-3.0-or-later
//! What keeps Tessera from arranging windows: a broken file or a stop.

use super::PreferencesModel;

/// Localized configuration problem. Only Preferences receives the source excerpt.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ConfigurationFault {
    pub title: String,
    pub code: Option<String>,
    pub reason: String,
}

impl PreferencesModel {
    /// Status to display in place of the ordinary header text.
    pub fn organization_warning(&self) -> Option<tessera_i18n::Message> {
        if self.stopped {
            Some(tessera_i18n::ids::ERROR_WINDOW_STOPPED)
        } else {
            self.configuration_fault
                .as_ref()
                .map(|_| tessera_i18n::ids::UI_CONFIG_PAUSED)
        }
    }

    /// Why the organization switch cannot be used right now.
    pub fn pause_reason(&self) -> Option<tessera_i18n::Message> {
        if self.stopped {
            Some(tessera_i18n::ids::ERROR_WINDOW_STOPPED)
        } else {
            self.configuration_fault
                .as_ref()
                .map(|_| tessera_i18n::ids::ERROR_CONFIG_PAUSED)
        }
    }
}

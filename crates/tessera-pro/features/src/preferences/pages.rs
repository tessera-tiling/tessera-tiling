// SPDX-License-Identifier: Elastic-2.0
//! The state of the Pro pages the session fills, and the changes those pages send back.

use serde::de::DeserializeOwned;
use tessera_app::{AppError, PageHost, PagePort};
use tessera_i18n::ids;
use tessera_ui::preferences::navigation::SectionId;

use super::{
    agents, agents_pane, profiles, profiles_pane, sync, sync_pane, window_sessions,
    window_sessions_pane,
};

/// The page port of Pro.
#[derive(Clone, Copy, Debug, Default)]
pub struct ProPages;

impl PagePort for ProPages {
    fn state(&self, section: SectionId, host: &dyn PageHost) -> Option<serde_json::Value> {
        if section == agents::SECTION {
            serde_json::to_value(agents_pane::pane()).ok()
        } else if section == profiles::SECTION {
            serde_json::to_value(profiles_pane::pane(host)).ok()
        } else if section == sync::SECTION {
            serde_json::to_value(sync_pane::pane(host)).ok()
        } else if section == window_sessions::SECTION {
            serde_json::to_value(window_sessions_pane::pane(host)?).ok()
        } else {
            None
        }
    }

    fn apply(
        &self,
        host: &mut dyn PageHost,
        section: SectionId,
        change: serde_json::Value,
    ) -> Result<(), AppError> {
        if section == profiles::SECTION {
            return profiles_pane::apply(host, decode(change)?);
        }
        if section == sync::SECTION {
            return sync_pane::apply(host, decode(change)?);
        }
        if section == window_sessions::SECTION {
            return window_sessions_pane::apply(host, decode(change)?);
        }
        Err(AppError::new(ids::ERROR_COMMAND_UNAVAILABLE))
    }
}

/// A change no Pro page sends is refused, never guessed at.
fn decode<T: DeserializeOwned>(change: serde_json::Value) -> Result<T, AppError> {
    serde_json::from_value(change).map_err(|_| AppError::new(ids::ERROR_COMMAND_UNAVAILABLE))
}

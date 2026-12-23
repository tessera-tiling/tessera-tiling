// SPDX-License-Identifier: Elastic-2.0
//! The state of the Pro pages the session fills, and the changes those pages send back.

use std::collections::BTreeMap;

use serde::Serialize;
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
    fn pages(&self, host: &dyn PageHost) -> BTreeMap<String, serde_json::Value> {
        let mut pages = BTreeMap::new();
        insert(&mut pages, agents::SECTION, agents_pane::pane());
        insert(&mut pages, profiles::SECTION, &profiles_pane::pane(host));
        insert(&mut pages, sync::SECTION, &sync_pane::pane(host));
        // Without a sessions folder the page holds no state, and the section is not offered.
        if let Some(sessions) = window_sessions_pane::pane(host) {
            insert(&mut pages, window_sessions::SECTION, &sessions);
        }
        pages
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

fn insert<T: Serialize>(
    pages: &mut BTreeMap<String, serde_json::Value>,
    section: SectionId,
    state: &T,
) {
    if let Ok(state) = serde_json::to_value(state) {
        pages.insert(section.id().to_owned(), state);
    }
}

/// A change no Pro page sends is refused, never guessed at.
fn decode<T: DeserializeOwned>(change: serde_json::Value) -> Result<T, AppError> {
    serde_json::from_value(change).map_err(|_| AppError::new(ids::ERROR_COMMAND_UNAVAILABLE))
}

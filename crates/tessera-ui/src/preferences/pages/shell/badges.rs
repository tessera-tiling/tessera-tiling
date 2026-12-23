// SPDX-License-Identifier: GPL-3.0-or-later
//! Status badges for the Preferences sidebar.

use std::collections::BTreeMap;

use super::{Level, PreferencesModel, SectionId, TextRef};
use crate::preferences::sections::shown_collisions;

/// A count or status badge rendered as a [`crate::toolkit::component::Look::NavBadge`] on a sidebar [`crate::toolkit::component::NodeKind::NavItem`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavBadge {
    pub text: TextRef,
    pub level: Level,
}

/// Show the active agent listener and the number of shortcut conflicts in the sidebar.
pub fn section_badges(model: &PreferencesModel) -> BTreeMap<SectionId, NavBadge> {
    let mut badges = BTreeMap::new();
    if model.general.mcp_listener == crate::preferences::McpListenerState::Running
        && let Some(section) = SectionId::by_slug("agents")
    {
        badges.insert(
            section,
            NavBadge {
                text: TextRef::new(tessera_i18n::Message::from_bundle("ui-mcp-active")),
                level: Level::Success,
            },
        );
    }
    let conflicts = shown_collisions(model).len();
    if conflicts > 0 {
        badges.insert(
            SectionId::Shortcuts,
            NavBadge {
                text: TextRef::verbatim(conflicts.to_string()),
                level: Level::Warning,
            },
        );
    }
    badges
}

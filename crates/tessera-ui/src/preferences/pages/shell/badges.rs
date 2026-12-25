// SPDX-License-Identifier: GPL-3.0-or-later
//! Status badges for the Preferences sidebar.

use std::collections::BTreeMap;

use super::{Level, PreferencesModel, SectionId, TextArg, TextRef};
use crate::preferences::sections::shown_collisions;

/// A count or status badge rendered as a [`crate::toolkit::component::Look::NavBadge`] on a sidebar [`crate::toolkit::component::NodeKind::NavItem`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavBadge {
    pub text: TextRef,
    pub level: Level,
    /// What a screen reader says for the badge, in place of its text.
    pub spoken: TextRef,
}

/// Show the active agent listener and the number of shortcut conflicts in the sidebar.
pub fn section_badges(model: &PreferencesModel) -> BTreeMap<SectionId, NavBadge> {
    let mut badges = BTreeMap::new();
    if model.general.mcp_listener == crate::preferences::McpListenerState::Running
        && let Some(section) = SectionId::by_slug("agents")
    {
        let active = TextRef::new(tessera_i18n::Message::from_bundle("ui-mcp-active"));
        badges.insert(
            section,
            NavBadge {
                spoken: active.clone(),
                text: active,
                level: Level::Success,
            },
        );
    }
    let conflicts = shown_collisions(model).len();
    if conflicts > 0 {
        badges.insert(
            SectionId::Shortcuts,
            NavBadge {
                // The "!" says error without the colour; it is not spoken.
                text: TextRef::verbatim(format!("! {conflicts}")),
                level: Level::Failure,
                spoken: TextRef::new(tessera_i18n::Message::from_bundle(
                    "ui-debug-conflicts-count",
                ))
                .arg(
                    "count",
                    TextArg::Count(i64::try_from(conflicts).unwrap_or(i64::MAX)),
                ),
            },
        );
    }
    badges
}

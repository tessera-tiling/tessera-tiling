// SPDX-License-Identifier: GPL-3.0-or-later
//! The view that draws the page of a section, for a provider that loads one view per kind of
//! page. The provider maps each panel to its native type and decides nothing else.

use super::SectionId;
use tessera_i18n::Message;

/// The view that draws the page of a section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SectionPanel {
    Rules,
    Layouts,
    About,
    Areas,
    Shortcuts,
    /// Every section with no view of its own, the contributed ones included.
    Settings,
}

impl SectionPanel {
    pub const ALL: [Self; 6] = [
        Self::Rules,
        Self::Layouts,
        Self::About,
        Self::Areas,
        Self::Shortcuts,
        Self::Settings,
    ];

    /// The panel of `section`.
    pub const fn of(section: SectionId) -> Self {
        match section {
            SectionId::Rules => Self::Rules,
            SectionId::Layouts => Self::Layouts,
            SectionId::About => Self::About,
            SectionId::Session => Self::Areas,
            SectionId::Shortcuts => Self::Shortcuts,
            SectionId::Application
            | SectionId::Spacing
            | SectionId::Mouse
            | SectionId::Contributed(_) => Self::Settings,
        }
    }

    /// The name a provider picks its native view by.
    pub const fn role(self) -> &'static str {
        match self {
            Self::Rules => "rules",
            Self::Layouts => "layouts",
            Self::About => "about",
            Self::Areas => "areas",
            Self::Shortcuts => "shortcuts",
            Self::Settings => "settings",
        }
    }

    /// The panel whose [`Self::role`] is `role`.
    pub fn by_role(role: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|panel| panel.role() == role)
    }

    /// The title of the panel, when it has one apart from the heading of its page.
    pub const fn title_id(self) -> Option<Message> {
        match self {
            Self::Rules => Some(tessera_i18n::ids::UI_LABEL_RULES_LIST),
            Self::Layouts => Some(tessera_i18n::ids::UI_SECTION_LAYOUTS_AVAILABLE),
            Self::About | Self::Areas | Self::Shortcuts | Self::Settings => None,
        }
    }

    /// Whether the panel is the page itself: it opens with its section, no button opens it and
    /// there is no way back from it.
    pub const fn inline(self) -> bool {
        match self {
            Self::Rules
            | Self::Layouts
            | Self::About
            | Self::Areas
            | Self::Shortcuts
            | Self::Settings => true,
        }
    }
}

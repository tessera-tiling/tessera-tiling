// SPDX-License-Identifier: GPL-3.0-or-later
//! The navigation of the Preferences window: the ids of its items and the state that says which
//! page is open. A library sends a press on a nav item, or the choice of the compact
//! selector, and shows the section the state answers; it never decides which page is open nor
//! reads a section from a node id.

use crate::preferences::edit::Edit;
use crate::preferences::navigation::SectionId;
use crate::toolkit::id::{NodeId, Surface};

/// The sidebar of the Preferences window: the search above, the list of the nav rows below.
fn sidebar_id() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("sidebar")
}

/// The list of the sidebar, the scroll area under the search and the parent of every nav item.
#[must_use]
pub fn list_id() -> NodeId {
    sidebar_id().child("list")
}

/// The id of the nav item of `section`.
#[must_use]
pub fn item_id(section: SectionId) -> NodeId {
    list_id().keyed("nav-item", section.id())
}

/// The section a nav item stands for; `None` for any other node.
#[must_use]
pub fn section_of(id: &NodeId) -> Option<SectionId> {
    SectionId::from_id(id.key("nav-item")?)
}

/// The id of the nav row of the permissions page: a row of the sidebar list that no section stands
/// for, listed only while the state says so ([`ShellState`](super::shell_state::ShellState)).
#[must_use]
pub fn permission_item_id() -> NodeId {
    list_id().keyed("nav-item", crate::PERMISSIONS_PAGE)
}

/// The id of the compact selector, which lists the sections the sidebar lists, in its order.
#[must_use]
pub fn selector_id() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("compact-nav")
        .child("selector")
}

/// Which page is open among the sections the window offers.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavState {
    sections: Vec<SectionId>,
    shown: SectionId,
}

impl NavState {
    /// The window offering `sections`, in navigation order, with `shown` open.
    #[must_use]
    pub const fn new(sections: Vec<SectionId>, shown: SectionId) -> Self {
        Self { sections, shown }
    }

    /// The section whose page is open.
    #[must_use]
    pub const fn shown(&self) -> SectionId {
        self.shown
    }

    /// What the user did to the navigation: a press on the nav item of a section, or the choice
    /// of its place in the compact selector. The answer is the section that opens, `None` when
    /// the input opens nothing (the page is open already, the window does not offer the section,
    /// the node is not the navigation).
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Option<SectionId> {
        let section = match input {
            Edit::Press => section_of(node),
            Edit::Choice(index) if *node == selector_id() => self.sections.get(index).copied(),
            _ => None,
        }?;
        if section == self.shown || !self.sections.contains(&section) {
            return None;
        }
        self.shown = section;
        Some(section)
    }
}

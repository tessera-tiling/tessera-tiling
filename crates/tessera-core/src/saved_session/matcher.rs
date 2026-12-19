// SPDX-License-Identifier: GPL-3.0-or-later
//! Pairs saved entries with open windows.

use crate::layout::WindowId;
use crate::model::ApplicationIdentity;
use crate::observed::WindowTitle;

use super::SessionEntry;

/// An open window as the matcher sees it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenWindow {
    pub id: WindowId,
    /// Position in the stacking order, `0` for the topmost window.
    pub stacking: u32,
    pub identity: ApplicationIdentity,
    pub title: Option<WindowTitle>,
}

impl OpenWindow {
    fn matches(&self, entry: &SessionEntry) -> bool {
        let identity = self.identity.get_field(entry.app.field) == Some(entry.app.value.as_str());
        let title = match (&entry.title_pattern, &self.title) {
            (None, _) => true,
            (Some(pattern), Some(title)) => glob_match::glob_match(pattern, title.as_str()),
            (Some(_), None) => false,
        };
        identity && title
    }
}

/// The window each entry takes, one per entry in `entries` order.
///
/// Entries are served in file order. Each takes the topmost window not yet taken
/// whose identity value in the entry's field equals the saved value exactly and
/// whose title matches the entry's title pattern, if it has one. Equal stacking
/// positions fall back to the lowest window id, so the result never depends on the
/// order of `windows`.
pub fn match_windows(entries: &[SessionEntry], windows: &[OpenWindow]) -> Vec<Option<WindowId>> {
    let mut free: Vec<&OpenWindow> = windows.iter().collect();
    free.sort_by_key(|window| (window.stacking, window.id));
    entries
        .iter()
        .map(|entry| {
            let index = free.iter().position(|window| window.matches(entry))?;
            Some(free.remove(index).id)
        })
        .collect()
}

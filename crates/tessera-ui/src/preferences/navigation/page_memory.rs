// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::Cell;

use super::SectionId;

/// The last page the reader used outside Help, for one UI provider.
///
/// The provider that presents the window owns one value, so two providers (or
/// two tests) never share a page.
#[derive(Debug, Default)]
pub struct PageMemory {
    last: Cell<Option<SectionId>>,
}

impl PageMemory {
    /// Records that the reader is on `section`; a Help page leaves the last page
    /// as it was (see [`last_preference_page`]).
    pub fn remember(&self, section: SectionId) {
        match self.last.get() {
            Some(previous) => self.last.set(Some(last_preference_page(section, previous))),
            None if section.is_help() => {}
            None => self.last.set(Some(section)),
        }
    }

    /// The last page the reader used outside Help, `None` before the first one.
    #[must_use]
    pub fn recall(&self) -> Option<SectionId> {
        self.last.get()
    }

    /// Forgets the last page: the next window opens on the page its model names.
    pub fn forget(&self) {
        self.last.set(None);
    }
}

/// The window reopens on `current` unless it is a help page, otherwise `previous`.
/// Help is a place to read, not the place to return to.
pub fn last_preference_page(current: SectionId, previous: SectionId) -> SectionId {
    if current.is_help() { previous } else { current }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Evidence for one direction of a keyboard walk, independent of cycle detection.

/// A return to navigation counts only after focus entered the open page.
#[derive(Default)]
pub struct PageVisit {
    entered: bool,
}

impl PageVisit {
    /// Record whether the newly focused element belongs to the page content.
    pub fn observe(&mut self, in_page: bool) {
        self.entered |= in_page;
    }

    /// Did this pass reach at least one page descendant?
    #[must_use]
    pub fn entered(&self) -> bool {
        self.entered
    }
}

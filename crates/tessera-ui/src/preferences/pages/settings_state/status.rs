// SPDX-License-Identifier: GPL-3.0-or-later
//! The screen state of the settings pages, and the answers they wait for.

use super::*;

impl<P: Profile> SettingsState<P> {
    /// Whether the margins of the Spacing page edit one distance per side.
    pub const fn sides(&self) -> bool {
        self.sides
    }

    /// Tracks the draft of the row of `node` and builds the tree again.
    pub(super) fn settled(&mut self, node: &NodeId) -> Result<(), RowsError> {
        if let Some(row) = node.key("row") {
            let held = self.unsaved.get(row).is_some_and(Unsaved::shown)
                || self.refusals.contains_key(row);
            self.drafts.track(node, held);
        }
        self.rebuild()
    }

    /// The change the state sent to the session and the answer of the session, for the window
    /// to record in its notices: the band of a failed save and the toast of a saved one.
    /// `None` while the state has sent nothing.
    pub fn take_answer(&mut self) -> Option<(PreferencesChange, Result<(), ChangeFailure>)> {
        self.sent.take()
    }

    /// Sends `change` to the session again, as the retry of the band does: the very same
    /// change the reader asked for, and its answer settles the row that asked.
    pub fn resend(&self, change: PreferencesChange) -> Vec<PageEffect> {
        vec![PageEffect::Submit(change)]
    }
}

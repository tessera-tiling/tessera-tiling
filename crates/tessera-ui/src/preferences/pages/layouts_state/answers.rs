// SPDX-License-Identifier: GPL-3.0-or-later
//! A change the page asks the session for, and what the answer does to the control that asked.

use super::LayoutsPageState;
use crate::preferences::pages::driver::PageEffect;
use crate::preferences::pages::layouts::{self, detail_id, page_id};
use crate::preferences::{ChangeFailure, PreferencesChange};
use crate::toolkit::component::{TextArg, TextRef};
use crate::toolkit::id::NodeId;
use crate::toolkit::profile::Profile;

impl<P: Profile> LayoutsPageState<P> {
    /// The session answered a change: one this page asked for, or the retry of one it could not
    /// write. The page shows what it came to.
    pub fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if let Some(then) = self.awaiting.answered(change) {
            return then(self, outcome.clone());
        }
        if let Some(node) = self.unsaved.retried(change) {
            return self.settle(change, &node, outcome.clone());
        }
        let from_rows = self.rows.change_answered(change, outcome);
        if from_rows.is_empty() {
            return from_rows;
        }
        let page = page_id(&self.content);
        self.session_changed();
        let mut effects = vec![PageEffect::Realize];
        effects.extend(from_rows.into_iter().filter_map(|effect| match effect {
            PageEffect::RefreshControl(control) => {
                Some(PageEffect::RefreshControl(layouts::placed(&page, &control)))
            }
            PageEffect::Realize => None,
            other => Some(other),
        }));
        effects
    }

    /// `change` for the monitor whose layout the page shows, when it changes that layout.
    pub(super) fn on_shown_monitor(&self, change: PreferencesChange) -> PreferencesChange {
        match (self.shown().model.preferences.layout_output, change) {
            (
                Some(output),
                change @ (PreferencesChange::SelectLayout(_)
                | PreferencesChange::SetMainPaneCount(_)
                | PreferencesChange::SetMainPaneRatio(_)),
            ) => PreferencesChange::OnOutput {
                output,
                change: Box::new(change),
            },
            (_, change) => change,
        }
    }

    /// Asks the session for the `change` of the control `node`.
    pub(super) fn send(&mut self, change: PreferencesChange, node: &NodeId) -> Vec<PageEffect> {
        self.drafts.track(node, true);
        let change = self.on_shown_monitor(change);
        let (asked, node) = (change.clone(), node.clone());
        vec![self.awaiting.ask(change, move |state, outcome| {
            state.settle(&asked, &node, outcome)
        })]
    }

    /// What an answer of the session does to the control that asked: the line under the gallery
    /// or the table says why a rejection did not apply; a value the session could not write
    /// stays in the control, and is the window's to say.
    fn settle(
        &mut self,
        change: &PreferencesChange,
        node: &NodeId,
        outcome: Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        match outcome {
            Err(failure) if failure.is_not_saved() => self.unsaved.failed(node, change),
            Err(failure) => {
                self.unsaved.remove(node);
                let gallery = node.is_under(&detail_id(&page_id(&self.content)));
                self.refuse(gallery, Some(refused(&failure)));
            }
            Ok(()) => {
                let now = (self.snapshot)();
                self.unsaved.saved(node, change, &now.model.preferences);
            }
        }
        self.finished()
    }

    /// Sets or clears the line under the gallery (`gallery`) or the table.
    pub(super) fn refuse(&mut self, gallery: bool, reason: Option<TextRef>) {
        if gallery {
            self.refusals.gallery = reason;
        } else {
            self.refusals.table = reason;
        }
    }
}

/// What a refused change says under its part of the page.
pub(super) fn refused(failure: &ChangeFailure) -> TextRef {
    TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CHANGE_REFUSED)
        .arg("reason", TextArg::Data(failure.message().to_owned()))
}

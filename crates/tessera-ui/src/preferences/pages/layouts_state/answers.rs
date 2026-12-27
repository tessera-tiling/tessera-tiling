// SPDX-License-Identifier: GPL-3.0-or-later
//! A change the page asks the session for, and what the answer does to the control that asked.

use super::LayoutsPageState;
use crate::preferences::edit::ControlId;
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
        let change = self.on_shown_monitor(change);
        let main_count = match &change {
            PreferencesChange::SetMainPaneCount(_) => true,
            PreferencesChange::OnOutput { change, .. } => {
                matches!(change.as_ref(), PreferencesChange::SetMainPaneCount(_))
            }
            _ => false,
        };
        if main_count && self.awaiting.is_waiting_for(&change) {
            return Vec::new();
        }

        self.drafts.track(node, true);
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
                let reason = self
                    .no_room(change, &failure)
                    .unwrap_or_else(|| refused(&failure));
                *self.refusal_of(node) = Some(reason);
                let mut effects = self.finished();
                effects.push(PageEffect::RefreshControl(node.clone()));
                return effects;
            }
            Ok(()) => {
                self.unsaved.remove(node);
            }
        }
        self.finished()
    }

    /// The place that says why an input of the control `node` was refused: the row of the number
    /// of main windows for that number, else the line under the gallery or the table.
    pub(super) fn refusal_of(&mut self, node: &NodeId) -> &mut Option<TextRef> {
        let detail = detail_id(&page_id(&self.content));
        if node.key("row") == Some(ControlId::MainPaneCount.id()) {
            &mut self.refusals.count
        } else if node.is_under(&detail) {
            &mut self.refusals.gallery
        } else {
            &mut self.refusals.table
        }
    }

    /// Why the session refused a number of main windows for which the monitor has no room. The
    /// monitor is named only among several.
    fn no_room(&self, change: &PreferencesChange, failure: &ChangeFailure) -> Option<TextRef> {
        let ChangeFailure::NoRoom { output, .. } = failure else {
            return None;
        };
        let change = match change {
            PreferencesChange::OnOutput { change, .. } => change,
            change => change,
        };
        let PreferencesChange::SetMainPaneCount(count) = change else {
            return None;
        };
        let count = TextArg::Count(i64::from(*count));
        Some(
            if self.shown().model.preferences.layout_suggestions.len() > 1 {
                TextRef::new(tessera_i18n::ids::UI_LAYOUTS_COUNT_NO_ROOM_ON)
                    .arg("count", count)
                    .arg("output", TextArg::Data(output.clone()))
            } else {
                TextRef::new(tessera_i18n::ids::UI_LAYOUTS_COUNT_NO_ROOM).arg("count", count)
            },
        )
    }

    /// Sets or clears the line under the gallery (`gallery`) or the table. What the reader does
    /// in the gallery next also ends the refusal of a number.
    pub(super) fn refuse(&mut self, gallery: bool, reason: Option<TextRef>) {
        if gallery {
            self.refusals.count = None;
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

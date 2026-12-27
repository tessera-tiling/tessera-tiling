// SPDX-License-Identifier: GPL-3.0-or-later
//! The cycle of layouts: a layout added to it or put in use, and what the page does once the
//! session answered.

use super::LayoutsPageState;
use super::answers::refused;
use crate::preferences::pages::cards;
use crate::preferences::pages::driver::PageEffect;
use crate::preferences::pages::layouts::{gallery_id, page_id};
use crate::preferences::{ChangeFailure, CycleAsk, CycleEdit, layout_message};
use crate::toolkit::component::{TextArg, TextRef};
use crate::toolkit::id::NodeId;
use crate::toolkit::profile::Profile;
use crate::view_model::pages::layouts::use_place;
use tessera_core::layout::LayoutId;

impl<P: Profile> LayoutsPageState<P> {
    /// Puts `layout`, the answer of the sheet "Add to the cycle"
    /// ([`DialogResult::Add`](crate::preferences::pages::dialogs::DialogResult)), at the end of the cycle.
    pub fn add_layout(&mut self, layout: LayoutId) -> Vec<PageEffect> {
        self.announcement = None;
        self.focus_return = None;
        self.dialog = None;
        let asked = self.add(layout);
        self.session_changed();
        let mut effects = vec![PageEffect::Realize];
        effects.extend(asked);
        effects
    }

    pub(super) fn add(&mut self, layout: LayoutId) -> Vec<PageEffect> {
        self.refuse(true, None);
        let step = self.cycle.add(layout);
        self.cycle_step(step, move |state, edit, failure| {
            if failure.is_none() && edit.select.is_some() {
                state.announcement = Some(
                    TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ADDED)
                        .arg("name", TextArg::Text(TextRef::new(layout_message(layout)))),
                );
            }
            Vec::new()
        })
    }

    pub(super) fn use_shown(&mut self) -> Vec<PageEffect> {
        self.refuse(true, None);
        let layout = self.cycle.shown();
        let place = use_place(&self.shown().model.preferences);
        let step = self.cycle.use_shown();
        self.cycle_step(step, move |state, edit, failure| {
            state.focus_return = state
                .cycle
                .shown_position()
                .or(edit.select)
                .and_then(|at| state.card_at(at));
            if failure.is_none() {
                state.announcement = Some(
                    TextRef::new(tessera_i18n::ids::UI_LAYOUTS_USED_NOTICE)
                        .arg(
                            "layout",
                            TextArg::Text(TextRef::new(layout_message(layout))),
                        )
                        .arg("place", place),
                );
            }
            Vec::new()
        })
    }

    /// Asks the session for the cycle edit `step` and, once it answered, brings the cycle to
    /// what the session took (or back to what it was) and runs `after` with the edit and the
    /// failure. An edit with nothing to ask is over at once.
    pub(super) fn cycle_step(
        &mut self,
        step: Result<CycleAsk, CycleEdit>,
        after: impl FnOnce(&mut Self, &CycleEdit, Option<&ChangeFailure>) -> Vec<PageEffect> + 'static,
    ) -> Vec<PageEffect> {
        match step {
            Err(edit) => {
                self.focus_card(&edit);
                after(self, &edit, None)
            }
            Ok(ask) => {
                let change = self.on_shown_monitor(ask.change.clone());
                vec![self.awaiting.ask(change, move |state, outcome| {
                    let (edit, failure) = match outcome {
                        Ok(()) => (state.cycle.accept(&ask), None),
                        Err(failure) => (ask.refused(&failure), Some(failure)),
                    };
                    state.focus_card(&edit);
                    if let Some(failure) = &failure
                        && !failure.is_not_saved()
                    {
                        state.refuse(true, Some(refused(failure)));
                    }
                    let next = after(state, &edit, failure.as_ref());
                    let mut effects = state.finished();
                    effects.extend(next);
                    effects
                })]
            }
        }
    }

    /// The card at `place` of the cycle.
    pub(super) fn card_at(&self, place: usize) -> Option<NodeId> {
        let layout = self.cycle.cycle().get(place)?;
        Some(cards::card_id(
            &gallery_id(&page_id(&self.content)),
            layout.key(),
        ))
    }

    pub(super) fn focus_card(&mut self, edit: &CycleEdit) {
        self.focus_return = edit.select.and_then(|at| self.card_at(at));
    }
}

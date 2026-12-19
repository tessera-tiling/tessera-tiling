// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout of the cycle moved to another place: by the Move menu, a drop or Alt plus an arrow.

use super::LayoutsPageState;
use crate::preferences::pages::driver::PageEffect;
use crate::preferences::pages::layouts::{CycleMove, detail_id, page_id};
use crate::preferences::{OrderArrow, layout_message};
use crate::toolkit::component::{TextArg, TextRef};
use crate::toolkit::id::NodeId;
use crate::toolkit::profile::Profile;

impl<P: Profile> LayoutsPageState<P> {
    pub(super) fn move_card(&mut self, place: usize, to: usize) -> Vec<PageEffect> {
        self.refuse(true, None);
        let Some(layout) = self.cycle.cycle().get(place).copied() else {
            return Vec::new();
        };
        let step = self.cycle.move_to(place, to);
        self.cycle_step(step, move |state, _, failure| {
            if failure.is_some() {
                return;
            }
            if let Some(at) = state.cycle.cycle().iter().position(|id| *id == layout)
                && at != place
            {
                state.announcement = Some(
                    TextRef::new(tessera_i18n::ids::UI_LAYOUTS_POSITION_CHANGED)
                        .arg(
                            "layout",
                            TextArg::Text(TextRef::new(layout_message(layout))),
                        )
                        .arg(
                            "position",
                            TextArg::Count(crate::preferences::labels::display_ordinal(at)),
                        )
                        .arg(
                            "count",
                            TextArg::Count(
                                i64::try_from(state.cycle.cycle().len()).unwrap_or(i64::MAX),
                            ),
                        ),
                );
            }
        })
    }

    /// The reader dropped the row at place `from` of the cycle onto place `to`, the place it
    /// holds once moved, or pressed the row's move shortcut. A place the cycle no longer has
    /// asks for nothing.
    pub fn move_layout(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        if self.cycle.move_to(from, to).is_err() {
            return Vec::new();
        }
        self.announcement = None;
        self.focus_return = None;
        self.dialog = None;
        let asked = self.move_card(from, to);
        self.session_changed();
        let mut effects = vec![PageEffect::Realize];
        effects.extend(asked);
        effects
    }

    /// The move Alt and `arrow` ask for on `node`: a cycle row moves itself, the card of the
    /// layout shown (or a control in it) moves the shown layout.
    pub fn reorder(&self, node: &NodeId, arrow: OrderArrow) -> Option<(usize, usize)> {
        let length = self.cycle.cycle().len();
        let from = self.place_of(node).or_else(|| {
            let card = detail_id(&page_id(&self.content));
            (*node == card || node.is_under(&card))
                .then(|| self.cycle.shown_position())
                .flatten()
        })?;
        let step = if arrow.moves_earlier() {
            CycleMove::Earlier
        } else {
            CycleMove::Later
        };
        Some((from, step.target(from, length)?))
    }

    /// The move a drop of the cycle row `node` onto the row `onto` asks for: the dragged layout
    /// takes the place of the other.
    pub fn drop_onto(&self, node: &NodeId, onto: &NodeId) -> Option<(usize, usize)> {
        Some((self.place_of(node)?, self.place_of(onto)?))
    }

    /// The place in the cycle of the row `node`.
    fn place_of(&self, node: &NodeId) -> Option<usize> {
        (0..self.cycle.cycle().len()).find(|&place| self.card_at(place).as_ref() == Some(node))
    }
}

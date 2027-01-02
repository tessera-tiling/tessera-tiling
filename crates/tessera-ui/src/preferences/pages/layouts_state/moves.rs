// SPDX-License-Identifier: GPL-3.0-or-later
//! A layout of the cycle moved to another place: by the Move menu, a drop or Alt plus an arrow.

use super::LayoutsPageState;
use crate::preferences::pages::awaiting::MoveTo;
use crate::preferences::pages::driver::PageEffect;
use crate::preferences::pages::layouts::{CycleMove, detail_id, page_id};
use crate::preferences::{OrderArrow, layout_message};
use crate::toolkit::component::{TextArg, TextRef};
use crate::toolkit::id::NodeId;
use crate::toolkit::profile::Profile;
use tessera_core::layout::LayoutId;

impl<P: Profile> LayoutsPageState<P> {
    pub(super) fn move_from_menu(&mut self, from: usize, target: CycleMove) -> Vec<PageEffect> {
        let cycle = self.cycle.cycle();
        let target = match target {
            CycleMove::Start => MoveTo::Start,
            CycleMove::Earlier => MoveTo::Earlier,
            CycleMove::Later => MoveTo::Later,
            CycleMove::End => MoveTo::End,
        };
        let first = self.moves.push(cycle[from], target);
        self.next_move(first)
    }

    fn next_move(&mut self, next: Option<(LayoutId, MoveTo<LayoutId>)>) -> Vec<PageEffect> {
        let cycle = self.cycle.cycle();
        let resolved = self.moves.resolve(next, cycle.len(), |id| {
            cycle.iter().position(|held| held == id)
        });
        match resolved {
            Some((layout, from, to)) => self.move_card(layout, from, to),
            None => Vec::new(),
        }
    }

    fn move_card(&mut self, layout: LayoutId, place: usize, to: usize) -> Vec<PageEffect> {
        self.refuse(true, None);
        let step = self.cycle.move_to(place, to);
        self.cycle_step(step, move |state, _, failure| {
            if failure.is_some() {
                state.moves.next(false);
                return Vec::new();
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
            let next = state.moves.next(true);
            state.next_move(next)
        })
    }

    /// The reader dropped the row at place `from` of the cycle onto place `to`.
    pub fn move_layout(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        let cycle = self.cycle.cycle();
        if from == to || from >= cycle.len() || to >= cycle.len() {
            return Vec::new();
        }
        self.queue_layout_move(cycle[from], MoveTo::drop_onto(from, to, cycle[to]))
    }

    pub(crate) fn move_layout_by_key(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        let Some(&layout) = self.cycle.cycle().get(from) else {
            return Vec::new();
        };
        self.queue_layout_move(layout, MoveTo::step(from, to))
    }

    fn queue_layout_move(&mut self, layout: LayoutId, target: MoveTo<LayoutId>) -> Vec<PageEffect> {
        self.announcement = None;
        self.focus_return = None;
        self.dialog = None;
        let first = self.moves.push(layout, target);
        let asked = self.next_move(first);
        self.session_changed();
        let mut effects = vec![PageEffect::Realize];
        effects.extend(asked);
        effects
    }

    /// The move Alt and `arrow` ask for on `node`: a cycle row moves itself, the card of the
    /// layout shown (or a control in it) moves the shown layout. At the edge there is none, but
    /// while a move waits for its save the layout gets its own place twice.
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
        let to = step.target(from, length);
        Some((
            from,
            to.or_else(|| self.moves.is_waiting().then_some(from))?,
        ))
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

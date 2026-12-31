// SPDX-License-Identifier: GPL-3.0-or-later
//! Moving, removing and restoring rules.

use super::*;
use crate::preferences::pages::rules::unmoved_reason;
use crate::preferences::{OrderArrow, WorkspaceAssignmentRow};

pub(super) struct AreaKey(WorkspaceAssignmentRow, usize);

impl AreaKey {
    fn at(rows: &[WorkspaceAssignmentRow], at: usize) -> Option<Self> {
        let row = rows.get(at)?;
        let before = rows[..at].iter().filter(|other| *other == row).count();
        Some(Self(row.clone(), before))
    }

    fn rank(&self, rows: &[WorkspaceAssignmentRow]) -> Option<usize> {
        rows.iter()
            .enumerate()
            .filter(|(_, row)| **row == self.0)
            .nth(self.1)
            .map(|(rank, _)| rank)
    }
}

impl RulesPageState {
    /// The row that takes the focus once the rule at `place` of the list of `source` is gone:
    /// the rule that stands there now, else the last of that list, else the button that makes
    /// a rule.
    pub(super) fn row_after_removal(&self, place: usize, source: RuleSource) -> NodeId {
        let rows = self.state.rows();
        let page = page_id(&self.content());
        let same =
            |row: &RuleRow| std::mem::discriminant(&row.source) == std::mem::discriminant(&source);
        crate::preferences::pages::driver::focus_after_removal(
            place,
            (0..rows.len()).filter(|&at| same(&rows[at])),
            |at| row_node(&page, &rows, at),
            || self.new_button(),
        )
    }

    /// The undo brought the removed rule back: its pencil takes the focus, in the place it
    /// left.
    pub(super) fn restored(&mut self) {
        self.announcement = Some(TextRef::new(tessera_i18n::ids::UI_RULES_RESTORED));
        let (Some(place), rows) = (self.removed_at.take(), self.state.rows()) else {
            return;
        };
        self.focus_return = rows.len().checked_sub(1).map(|last| {
            let place = place.min(last);
            control_id(&row_node(&page_id(&self.content()), &rows, place), "edit")
        });
    }

    /// The area rule now at `to` has moved there: it is announced and keeps the focus.
    pub(super) fn moved(&mut self, to: usize) {
        let rows = self.state.rows();
        let Some(place) = rows
            .iter()
            .position(|row| row.source == RuleSource::Assignment { index: to })
        else {
            return;
        };
        self.announcement = Some(
            TextRef::new(tessera_i18n::ids::UI_RULES_ORDER_MOVED)
                .arg("rule", TextArg::Data(self.state.row_sentence(&rows[place])))
                .arg(
                    "position",
                    TextArg::Count(crate::preferences::labels::display_ordinal(to)),
                ),
        );
        self.focus_return = Some(row_node(&page_id(&self.content()), &rows, place));
    }

    /// The place of the area rule whose row is `node` or holds it: a rule with several titles has
    /// a row for each one, so the place of a row is not that of its rule.
    fn rule_of(&self, node: &NodeId) -> Option<usize> {
        let (rows, page) = (self.state.rows(), page_id(&self.content()));
        let at = (0..rows.len()).find(|&at| {
            let row = row_node(&page, &rows, at);
            *node == row || node.is_under(&row)
        })?;
        self.state.area_index(&rows[at])
    }

    /// The move a drop of the row `node` onto the row `onto` asks for, as places of rules.
    pub fn drop_onto(&self, node: &NodeId, onto: &NodeId) -> Option<(usize, usize)> {
        Some((self.rule_of(node)?, self.rule_of(onto)?))
    }

    /// The move Alt and `arrow` ask for on the row `node` of an area rule or on a control in it,
    /// as places of rules. A rule at that end keeps its place; an exception has no order.
    pub fn reorder(&self, node: &NodeId, arrow: OrderArrow) -> Option<(usize, usize)> {
        let from = self.rule_of(node)?;
        let earlier = arrow.moves_earlier();
        let to = match (self.state.can_move_area_rule(from, earlier), earlier) {
            (false, _) => from,
            (true, true) => from - 1,
            (true, false) => from + 1,
        };
        Some((from, to))
    }

    /// The keys move the area rule at `from` one place. A rule that keeps its place says why, and
    /// the focus stays where it is.
    pub(crate) fn move_rule_by_key(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        self.announcement = None;
        self.focus_return = None;
        if from == to {
            self.announcement = unmoved_reason(&self.state, from, from == 0)
                .map(|(_, reason)| TextRef::new(reason));
            return Vec::new();
        }
        let target = if to < from {
            MoveTo::Earlier
        } else {
            MoveTo::Later
        };
        self.queue_move(from, target)
    }

    /// The reader dropped an area rule at `from` onto the place `to`: it moves one place at
    /// a time as the buttons move it, the first refusal stops it, and the row it reached
    /// takes the focus and is what assistive technology hears.
    pub fn move_rule_to(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        self.announcement = None;
        self.focus_return = None;
        if from == to {
            return Vec::new();
        }
        let Some(other) = AreaKey::at(&self.state.area_order(), to) else {
            return Vec::new();
        };
        self.queue_move(from, MoveTo::drop_onto(from, to, other))
    }

    pub(super) fn queue_move(&mut self, from: usize, target: MoveTo<AreaKey>) -> Vec<PageEffect> {
        let Some(item) = AreaKey::at(&self.state.area_order(), from) else {
            return Vec::new();
        };
        let first = self.moves.push(item, target);
        self.next_move(first)
    }

    fn next_move(&mut self, next: Option<(AreaKey, MoveTo<AreaKey>)>) -> Vec<PageEffect> {
        let positions = {
            let rows = self.state.area_order();
            self.moves
                .resolve(next, rows.len(), |item| item.rank(&rows))
        };
        match positions {
            Some((_, from, to)) => self.move_step(from, to, self.state.rows()),
            None => Vec::new(),
        }
    }

    /// One step of [`move_rule_to`](Self::move_rule_to): the rule now at `at` goes one place
    /// towards `to`. A refusal after some steps leaves the earlier steps moved: the page
    /// shows them.
    fn move_step(&mut self, at: usize, to: usize, before: Vec<RuleRow>) -> Vec<PageEffect> {
        let earlier = to < at;
        let ask = (at != to)
            .then(|| self.state.ask_move_area_rule(at, earlier))
            .flatten();
        let Some(ask) = ask else {
            self.moved(at);
            let mut effects = self.finished(&before);
            let next = self.moves.next(true);
            effects.extend(self.next_move(next));
            return effects;
        };
        let next = if earlier { at - 1 } else { at + 1 };
        vec![self.awaiting.ask(ask.change.clone(), move |page, outcome| {
            if page.state.settle(ask, &outcome).is_err() {
                page.moves.next(false);
                return page.finished(&before);
            }
            page.move_step(next, to, before)
        })]
    }

    /// What the page shows once an input or an answer is over: an editor of a rule that
    /// changed closes, the trees are built again and the focus goes somewhere that exists.
    pub(super) fn finished(&mut self, before: &[RuleRow]) -> Vec<PageEffect> {
        self.close_stale_editor(before);
        self.rebuild();
        if self
            .focus_return
            .as_ref()
            .is_some_and(|id| self.tree.get(id).is_none())
        {
            self.focus_return = Some(self.new_button());
        }
        vec![PageEffect::Realize]
    }

    /// Asks the session for `ask`; once it answered, the model of the state settles, `after`
    /// runs with what the session said, and the page builds its trees again.
    pub(super) fn ask_rule(
        &mut self,
        ask: RuleAsk,
        after: impl FnOnce(&mut Self, &Result<(), ChangeFailure>) -> Vec<PageEffect> + 'static,
    ) -> Vec<PageEffect> {
        let before = self.state.rows();
        vec![self.awaiting.ask(ask.change.clone(), move |page, outcome| {
            let settled = page.state.settle(ask, &outcome);
            let extra = after(page, &settled);
            let mut effects = page.finished(&before);
            effects.extend(extra);
            effects
        })]
    }
}

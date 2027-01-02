// SPDX-License-Identifier: GPL-3.0-or-later
//! What a page does with the answer to a change it asked the session for.
//!
//! A page never reads the session's answer inside its input handler: it returns
//! [`PageEffect::Submit`] and hears the answer later, through
//! [`PreferencesPage::change_answered`](super::driver::PreferencesPage::change_answered). The
//! page registers what it does with that answer when it asks, so the rest of an edit stays
//! next to the part that began it.

use std::collections::VecDeque;

use super::driver::PageEffect;
use crate::preferences::{ChangeFailure, PreferencesChange};

/// What the page `S` does once the session answered one change.
pub type Then<S> = Box<dyn FnOnce(&mut S, Result<(), ChangeFailure>) -> Vec<PageEffect>>;

/// The changes a page asked for and has not heard back, each with what to do with its answer.
/// Equal changes in flight are answered in the order they were asked.
pub struct Awaiting<S> {
    waiting: Vec<(PreferencesChange, Then<S>)>,
}

impl<S> Default for Awaiting<S> {
    fn default() -> Self {
        Self {
            waiting: Vec::new(),
        }
    }
}

impl<S> Awaiting<S> {
    /// Asks for `change`: the effect to return, and `then` to run with the answer.
    pub fn ask(
        &mut self,
        change: PreferencesChange,
        then: impl FnOnce(&mut S, Result<(), ChangeFailure>) -> Vec<PageEffect> + 'static,
    ) -> PageEffect {
        self.waiting.push((change.clone(), Box::new(then)));
        PageEffect::Submit(change)
    }

    /// What the page does with the answer to `change`; `None` when it asked nothing equal, or
    /// when the page that asked is gone.
    pub fn answered(&mut self, change: &PreferencesChange) -> Option<Then<S>> {
        let at = self.waiting.iter().position(|(asked, _)| asked == change)?;
        Some(self.waiting.remove(at).1)
    }

    /// Whether `change` is already waiting for its answer.
    #[must_use]
    pub fn is_waiting_for(&self, change: &PreferencesChange) -> bool {
        self.waiting.iter().any(|(asked, _)| asked == change)
    }

    /// Whether a change is still waiting for its answer.
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }
}

/// A move interpreted against the confirmed order when its turn comes.
pub enum MoveTo<I> {
    Earlier,
    Later,
    Start,
    End,
    Before(I),
    After(I),
}

impl<I> MoveTo<I> {
    /// The step a key asks for from place `from` to place `to`. An item at the edge gets its own
    /// place twice: the key points past that edge.
    pub fn step(from: usize, to: usize) -> Self {
        if to < from || (to == from && from == 0) {
            Self::Earlier
        } else {
            Self::Later
        }
    }

    /// The destination of a drop onto `other` in the order the reader saw.
    pub fn drop_onto(from: usize, to: usize, other: I) -> Self {
        if to < from {
            Self::Before(other)
        } else {
            Self::After(other)
        }
    }

    /// Resolve a move after the previous save, without changing which item it moves.
    fn resolve(
        &self,
        from: usize,
        len: usize,
        rank: impl FnOnce(&I) -> Option<usize>,
    ) -> Option<usize> {
        let to = match self {
            Self::Earlier => from.checked_sub(1)?,
            Self::Later => from + 1,
            Self::Start => 0,
            Self::End => len.checked_sub(1)?,
            Self::Before(other) => {
                let at = rank(other)?;
                at - usize::from(from < at)
            }
            Self::After(other) => {
                let at = rank(other)?;
                at + usize::from(from > at)
            }
        };
        (to < len && from != to).then_some(to)
    }
}

/// Holds unsent move intents while one move waits for its save to finish.
pub struct MoveQueue<I>(Option<VecDeque<(I, MoveTo<I>)>>);

impl<I> Default for MoveQueue<I> {
    fn default() -> Self {
        Self(None)
    }
}

impl<I> MoveQueue<I> {
    /// Whether a move waits for its save. The order may then change before the next one runs.
    pub const fn is_waiting(&self) -> bool {
        self.0.is_some()
    }

    /// Starts a move if idle. Otherwise waits without submitting another save.
    pub fn push(&mut self, item: I, target: MoveTo<I>) -> Option<(I, MoveTo<I>)> {
        if let Some(waiting) = &mut self.0 {
            waiting.push_back((item, target));
            None
        } else {
            self.0 = Some(VecDeque::new());
            Some((item, target))
        }
    }

    /// Takes the next intent after acceptance, or discards dependent moves after refusal.
    pub fn next(&mut self, accepted: bool) -> Option<(I, MoveTo<I>)> {
        if accepted && let Some(next) = self.0.as_mut().and_then(VecDeque::pop_front) {
            return Some(next);
        }
        self.0 = None;
        None
    }

    /// Finds the next move that still changes the confirmed order.
    pub fn resolve(
        &mut self,
        mut next: Option<(I, MoveTo<I>)>,
        len: usize,
        rank: impl Fn(&I) -> Option<usize>,
    ) -> Option<(I, usize, usize)> {
        while let Some((item, target)) = next {
            if let Some(from) = rank(&item)
                && let Some(to) = target.resolve(from, len, &rank)
            {
                return Some((item, from, to));
            }
            next = self.next(true);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Page {
        awaiting: Awaiting<Page>,
        heard: Vec<(u8, bool)>,
    }

    impl Page {
        fn ask(&mut self, change: PreferencesChange, tag: u8) -> PageEffect {
            self.awaiting.ask(change, move |page, outcome| {
                page.heard.push((tag, outcome.is_ok()));
                vec![PageEffect::Realize]
            })
        }

        fn answer(&mut self, change: &PreferencesChange, outcome: Result<(), ChangeFailure>) {
            if let Some(then) = self.awaiting.answered(change) {
                then(self, outcome);
            }
        }
    }

    #[test]
    fn equal_changes_are_answered_in_the_order_they_were_asked() {
        let change = PreferencesChange::SetTilingEnabled(true);
        let mut page = Page::default();
        assert_eq!(
            page.ask(change.clone(), 1),
            PageEffect::Submit(change.clone())
        );
        page.ask(change.clone(), 2);
        page.answer(&change, Ok(()));
        page.answer(&change, Err(ChangeFailure::Rejected("no".to_owned())));
        assert_eq!(page.heard, [(1, true), (2, false)]);
        assert!(!page.awaiting.is_waiting());
    }

    #[test]
    fn an_answer_nobody_asked_for_changes_nothing() {
        let mut page = Page::default();
        page.ask(PreferencesChange::SetTilingEnabled(true), 1);
        page.answer(&PreferencesChange::SetTilingEnabled(false), Ok(()));
        assert!(page.heard.is_empty());
        assert!(page.awaiting.is_waiting());
    }
}

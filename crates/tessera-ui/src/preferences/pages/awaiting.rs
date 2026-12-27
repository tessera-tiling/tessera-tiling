// SPDX-License-Identifier: GPL-3.0-or-later
//! What a page does with the answer to a change it asked the session for.
//!
//! A page never reads the session's answer inside its input handler: it returns
//! [`PageEffect::Submit`] and hears the answer later, through
//! [`PreferencesPage::change_answered`](super::driver::PreferencesPage::change_answered). The
//! page registers what it does with that answer when it asks, so the rest of an edit stays
//! next to the part that began it.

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

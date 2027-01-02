// SPDX-License-Identifier: GPL-3.0-or-later
//! A page under test with the session it asks for changes: the session answers inside the
//! call, so a test reads the effects the window would act on after the answers came back.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::pages::state::RowsState;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::profile::Profile;

/// What the page does with the answer of the session to one of its changes.
type Hear<S> = fn(&mut S, &PreferencesChange, &Result<(), ChangeFailure>) -> Vec<PageEffect>;

/// A page state with the session that answers its changes. Derefs to the page.
pub struct Rig<S> {
    pub page: S,
    session: Box<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    hear: Hear<S>,
    refusals: Rc<RefCell<Vec<ChangeFailure>>>,
}

impl<S> Rig<S> {
    /// A page that hears the answers of `session` through `hear`.
    pub fn with(
        page: S,
        session: impl Fn(PreferencesChange) -> Result<(), ChangeFailure> + 'static,
        hear: Hear<S>,
    ) -> Self {
        let refusals = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&refusals);
        Self {
            page,
            session: Box::new(move |change| {
                let answer = session(change);
                if let Err(failure) = &answer {
                    log.borrow_mut().push(failure.clone());
                }
                answer
            }),
            hear,
            refusals,
        }
    }

    /// Every refusal the session answered so far, in order.
    pub fn refusals(&self) -> Vec<ChangeFailure> {
        self.refusals.borrow().clone()
    }

    /// Hands every change of `effects` to the session and its answer back to the page; what is
    /// left is what the window shows or does.
    pub fn settle(&mut self, effects: Vec<PageEffect>) -> Vec<PageEffect> {
        let mut queue: VecDeque<PageEffect> = effects.into();
        let mut rest = Vec::new();
        while let Some(effect) = queue.pop_front() {
            let PageEffect::Submit(change) = effect else {
                rest.push(effect);
                continue;
            };
            let outcome = (self.session)(change.clone());
            for next in (self.hear)(&mut self.page, &change, &outcome)
                .into_iter()
                .rev()
            {
                queue.push_front(next);
            }
        }
        rest
    }
}

impl<S: PreferencesPage> Rig<S> {
    pub fn new(
        page: S,
        session: impl Fn(PreferencesChange) -> Result<(), ChangeFailure> + 'static,
    ) -> Self {
        Self::with(page, session, |page, change, outcome| {
            page.change_answered(change, outcome)
        })
    }

    /// The input `input` on `node`, with the answers of the session folded in.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Vec<PageEffect> {
        let effects = self.page.handle_event(node, input).unwrap_or_default();
        self.settle(effects)
    }
}
impl<P: Profile> Rig<RowsState<P>> {
    /// The rows page over the session: `on_control` with the answers folded in.
    pub fn over(
        page: RowsState<P>,
        session: impl Fn(PreferencesChange) -> Result<(), ChangeFailure> + 'static,
    ) -> Self {
        Self::with(page, session, RowsState::change_answered)
    }

    pub fn on_control(&mut self, node: &NodeId, input: Edit) -> Result<Vec<PageEffect>, RowsError> {
        let effects = self.page.on_control(node, input)?;
        Ok(self.settle(effects))
    }
}
impl<S> Deref for Rig<S> {
    type Target = S;

    fn deref(&self) -> &S {
        &self.page
    }
}

impl<S> DerefMut for Rig<S> {
    fn deref_mut(&mut self) -> &mut S {
        &mut self.page
    }
}

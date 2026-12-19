// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules state of the Rules page with the session that answers its changes, the way the
//! window does: each edit asks, the session answers inside the call, and the state settles on
//! the answer.

use std::ops::Deref;

use tessera_ui::preferences::{
    ChangeFailure, PreferencesChange, RuleAsk, RuleBehavior, RuleCondition, RuleEffect, RulesState,
};

/// A [`RulesState`] over a session. Derefs to the state.
pub struct RulesRig {
    rules: RulesState,
    session: Box<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
}

impl RulesRig {
    pub fn new(
        rules: RulesState,
        session: impl Fn(PreferencesChange) -> Result<(), ChangeFailure> + 'static,
    ) -> Self {
        Self {
            rules,
            session: Box::new(session),
        }
    }

    /// Sends the change of `ask` and settles the state on the answer.
    fn answer(&self, ask: RuleAsk) -> Result<(), ChangeFailure> {
        let outcome = (self.session)(ask.change.clone());
        self.rules.settle(ask, &outcome)
    }

    fn run(&self, ask: Option<RuleAsk>) -> Result<(), ChangeFailure> {
        ask.map_or(Ok(()), |ask| self.answer(ask))
    }

    /// Sends `change` as the editor does, outside any edit of the state.
    pub fn emit(&self, change: PreferencesChange) -> Result<(), ChangeFailure> {
        (self.session)(change)
    }

    pub fn remove(&self, position: usize) -> Result<(), ChangeFailure> {
        self.run(self.rules.ask_remove(position))
    }

    pub fn undo(&self) -> Result<(), ChangeFailure> {
        self.run(self.rules.ask_undo())
    }

    pub fn set_enabled(&self, position: usize, enabled: bool) -> Result<(), ChangeFailure> {
        self.run(self.rules.ask_set_enabled(position, enabled))
    }

    pub fn move_area_rule(&self, index: usize, earlier: bool) -> Result<(), ChangeFailure> {
        self.run(self.rules.ask_move_area_rule(index, earlier))
    }

    pub fn add_rule(
        &self,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
    ) -> Result<(), ChangeFailure> {
        self.answer(self.rules.ask_add_rule(app, condition, effect)?)
    }

    pub fn add_rule_with_behavior(
        &self,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
        behavior: RuleBehavior,
    ) -> Result<(), ChangeFailure> {
        self.answer(
            self.rules
                .ask_add_rule_with_behavior(app, condition, effect, behavior)?,
        )
    }

    pub fn replace_rule(
        &self,
        position: usize,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
    ) -> Result<(), ChangeFailure> {
        self.answer(
            self.rules
                .ask_replace_rule(position, app, condition, effect)?,
        )
    }

    pub fn replace_rule_with_behavior(
        &self,
        position: usize,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
        behavior: RuleBehavior,
    ) -> Result<(), ChangeFailure> {
        self.answer(
            self.rules
                .ask_replace_rule_with_behavior(position, app, condition, effect, behavior)?,
        )
    }

    pub fn apply_to_open_windows(
        &self,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
    ) -> Result<(), ChangeFailure> {
        self.answer(self.rules.ask_apply_to_open_windows(app, condition, effect))
    }
}

impl Deref for RulesRig {
    type Target = RulesState;

    fn deref(&self) -> &RulesState {
        &self.rules
    }
}

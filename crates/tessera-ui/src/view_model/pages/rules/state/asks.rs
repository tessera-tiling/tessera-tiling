// SPDX-License-Identifier: GPL-3.0-or-later
//! The changes the Rules page asks the session for: add, replace, remove, enable, move and undo.

use super::*;

impl RulesState {
    /// Asks to move the area rule one place; the model swaps only after the session accepts.
    /// `None` when the rule is at that end.
    pub fn ask_move_area_rule(&self, index: usize, earlier: bool) -> Option<RuleAsk> {
        if !self.can_move_area_rule(index, earlier) {
            return None;
        }
        let to = if earlier { index - 1 } else { index + 1 };
        Some(RuleAsk {
            change: PreferencesChange::MoveWorkspaceAssignment { index, to },
            then: Then::MoveArea { index, to },
        })
    }

    /// Asks to remove rule row at `position`; `None` when there is no such row.
    ///
    /// The change is the one the form builds ([`removal`]), so the page and the editor take a
    /// rule away the same way. A removal the session could not write waits for the host's
    /// retry: the undo is recorded when the session holds the removal.
    pub fn ask_remove(&self, position: usize) -> Option<RuleAsk> {
        let (change, undo) = removal(&self.model.borrow(), position)?;
        let mut expected = Rules::of(&self.model.borrow());
        expected.apply(&change);
        Some(RuleAsk {
            change,
            then: Then::Remove { undo, expected },
        })
    }

    /// Asks to turn the rule row at `position` on or off; `None` when there is no such row.
    /// The rule stays listed either way: the page shows the new state once the session took it.
    pub fn ask_set_enabled(&self, position: usize, enabled: bool) -> Option<RuleAsk> {
        let source = self
            .model
            .borrow()
            .rules()
            .rows
            .get(position)
            .map(|row| row.source)?;
        Some(RuleAsk {
            change: PreferencesChange::SetRuleEnabled { source, enabled },
            then: Then::SetEnabled { source, enabled },
        })
    }

    /// Asks to undo the last removal; `None` when there is nothing to undo. The undo is taken
    /// now and given back when the session refuses.
    pub fn ask_undo(&self) -> Option<RuleAsk> {
        let undo = self.undo.borrow_mut().take()?;
        let change = undo.restore(&self.model.borrow());
        Some(RuleAsk {
            change,
            then: Then::Undo { undo },
        })
    }

    /// Asks to add a new rule (Step 2 commit).
    ///
    /// # Errors
    ///
    /// The application is empty: nothing is asked.
    pub fn ask_add_rule(
        &self,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
    ) -> Result<RuleAsk, ChangeFailure> {
        self.ask_add_rule_with_behavior(app, condition, effect, RuleBehavior::default())
    }

    /// Asks to add a new rule with extended behavior flags (`open_in_main`, `sticky`,
    /// `open_fullscreen`, `float_placement`).
    ///
    /// # Errors
    ///
    /// The application is empty: nothing is asked.
    pub fn ask_add_rule_with_behavior(
        &self,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
        behavior: RuleBehavior,
    ) -> Result<RuleAsk, ChangeFailure> {
        let app = app.trim();
        if app.is_empty() {
            let msg = self.localizer.text("error-ui-rule-empty");
            *self.last_error.borrow_mut() = Some(msg.clone());
            return Err(ChangeFailure::Rejected(msg));
        }
        Ok(RuleAsk {
            change: PreferencesChange::AddRule {
                app: app.to_owned(),
                condition,
                effect,
                open_in_main: behavior.open_in_main,
                sticky: behavior.sticky,
                open_fullscreen: behavior.open_fullscreen,
                float_placement: behavior.float_placement,
            },
            then: Then::Add,
        })
    }

    /// Asks to replace the rule row at `position` with the one the editor describes: the same
    /// change the editor sends, so the session rewrites the row where it is.
    ///
    /// # Errors
    ///
    /// The application is empty or the row is gone: nothing is asked.
    pub fn ask_replace_rule(
        &self,
        position: usize,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
    ) -> Result<RuleAsk, ChangeFailure> {
        self.ask_replace_rule_with_behavior(
            position,
            app,
            condition,
            effect,
            RuleBehavior::default(),
        )
    }

    /// Asks to replace the rule row at `position` with extended behavior flags
    /// (`open_in_main`, `sticky`, `open_fullscreen`, `float_placement`).
    ///
    /// # Errors
    ///
    /// The application is empty or the row is gone: nothing is asked.
    pub fn ask_replace_rule_with_behavior(
        &self,
        position: usize,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
        behavior: RuleBehavior,
    ) -> Result<RuleAsk, ChangeFailure> {
        let app = app.trim();
        let rules = self.model.borrow().rules();
        let refusal = if app.is_empty() {
            Some(self.localizer.text("error-ui-rule-empty"))
        } else if rules.rows.get(position).is_none() {
            Some(self.localizer.text("ui-feedback-not-saved"))
        } else {
            None
        };
        if let Some(msg) = refusal {
            *self.last_error.borrow_mut() = Some(msg.clone());
            return Err(ChangeFailure::Rejected(msg));
        }
        let source = rules.rows[position].source;
        let title_position = rules.title_position(position);
        Ok(RuleAsk {
            change: PreferencesChange::ReplaceRule {
                source,
                title_position,
                app: app.to_owned(),
                condition,
                effect,
                open_in_main: behavior.open_in_main,
                sticky: behavior.sticky,
                open_fullscreen: behavior.open_fullscreen,
                float_placement: behavior.float_placement,
            },
            then: Then::Replace,
        })
    }

    /// Asks to apply the rule just saved to the windows that are already open.
    #[must_use]
    pub fn ask_apply_to_open_windows(
        &self,
        app: &str,
        condition: RuleCondition,
        effect: RuleEffect,
    ) -> RuleAsk {
        RuleAsk {
            change: PreferencesChange::ApplyRuleToOpenWindows {
                app: app.trim().to_owned(),
                condition,
                effect,
            },
            then: Then::Applied,
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! How a pending change settles once the session answers.

use super::*;

impl RulesState {
    /// The session answered `ask`: the page's own model takes what the session took, or keeps
    /// what it had. Answers the same outcome, so the caller can tell the refusal.
    ///
    /// # Errors
    ///
    /// The session refused the change.
    pub fn settle(
        &self,
        ask: RuleAsk,
        outcome: &Result<(), ChangeFailure>,
    ) -> Result<(), ChangeFailure> {
        let RuleAsk { change, then } = ask;
        if let Err(failure) = outcome {
            if !matches!(then, Then::MoveArea { .. }) {
                *self.last_error.borrow_mut() = Some(failure.message().to_owned());
            }
            match then {
                Then::Remove { undo, expected } if failure.is_not_saved() => {
                    *self.pending.borrow_mut() = Some(PendingRemoval { undo, expected });
                }
                Then::Undo { undo } => *self.undo.borrow_mut() = Some(undo),
                _ => {}
            }
            return Err(failure.clone());
        }
        match then {
            Then::MoveArea { index, to } => {
                self.model
                    .borrow_mut()
                    .workspace_assignment_rows
                    .swap(index, to);
            }
            Then::Remove { undo, expected } => {
                self.set_rules(expected);
                *self.undo.borrow_mut() = Some(undo);
                *self.pending.borrow_mut() = None;
                *self.last_error.borrow_mut() = None;
            }
            Then::SetEnabled { source, enabled } => {
                self.model.borrow_mut().set_rule_enabled(source, enabled);
                *self.last_error.borrow_mut() = None;
            }
            Then::Undo { .. } => {
                self.apply(&change);
                *self.last_error.borrow_mut() = None;
            }
            Then::Add => {
                if let PreferencesChange::AddRule {
                    app,
                    condition,
                    effect,
                    open_in_main,
                    sticky,
                    open_fullscreen,
                    float_placement,
                } = change
                {
                    self.add_to_model(
                        &app,
                        &condition,
                        effect,
                        RuleBehavior {
                            open_in_main,
                            sticky,
                            open_fullscreen,
                            float_placement,
                        },
                    );
                }
                *self.last_error.borrow_mut() = None;
            }
            Then::Replace => {
                if let PreferencesChange::ReplaceRule {
                    source,
                    title_position,
                    app,
                    condition,
                    effect,
                    open_in_main,
                    sticky,
                    open_fullscreen,
                    float_placement,
                } = change
                {
                    self.model.borrow_mut().replace_rule(
                        source,
                        title_position,
                        &app,
                        &condition,
                        effect,
                        RuleBehavior {
                            open_in_main,
                            sticky,
                            open_fullscreen,
                            float_placement,
                        },
                    );
                }
                *self.last_error.borrow_mut() = None;
            }
            Then::Applied => *self.last_error.borrow_mut() = None,
        }
        Ok(())
    }

    /// The page's own model after the session took a new rule.
    pub(super) fn add_to_model(
        &self,
        app: &str,
        condition: &RuleCondition,
        effect: RuleEffect,
        behavior: RuleBehavior,
    ) {
        let titles = condition.titles();
        let mut model = self.model.borrow_mut();
        let floating = |titles: Vec<String>| FloatingBundle {
            bundle_id: app.to_owned(),
            window_titles: titles,
            enabled: true,
            open_in_main: behavior.open_in_main,
            sticky: behavior.sticky,
            open_fullscreen: behavior.open_fullscreen,
            float_placement: behavior.float_placement,
        };
        let assigned = |titles: Vec<String>, destination| WorkspaceAssignmentRow {
            id: app.to_owned(),
            window_titles: titles,
            destination,
            enabled: true,
        };
        match effect {
            RuleEffect::Float => model.floating.applications.push(floating(titles)),
            RuleEffect::Workspace(destination) => model
                .workspace_assignment_rows
                .push(assigned(titles, destination)),
            RuleEffect::Both(destination) => {
                model.floating.applications.push(floating(titles.clone()));
                model
                    .workspace_assignment_rows
                    .push(assigned(titles, destination));
            }
        }
    }
}

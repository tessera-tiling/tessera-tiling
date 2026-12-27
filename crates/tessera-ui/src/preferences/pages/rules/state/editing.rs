// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening, saving and closing the rule editor.

use super::*;

impl RulesPageState {
    /// Opens the editor on a new rule, for `app` when the reader came from a window, and on
    /// the window's `title` when it gave one: the rule then matches a title that contains it.
    /// The focus goes back to the button that makes a rule when the editor closes.
    pub fn open_new_rule(&mut self, app: Option<&str>, title: Option<&str>) {
        self.open_new(self.new_button(), app, title);
    }

    pub(super) fn open_new(&mut self, opener: NodeId, app: Option<&str>, title: Option<&str>) {
        let mut form = RulesState::new_rule_form(app);
        if let Some(title) = title {
            form.match_by = RuleMatch::TitleContains;
            form.title = title.to_owned();
        }
        self.editor = Some(RuleEditor::new(form, None, opener));
        self.rebuild();
    }

    /// The page is being dropped: a pick by click it armed ends, once. Nothing else changes.
    pub fn leave(&mut self) {
        if let Some(editor) = self.editor.as_mut()
            && std::mem::take(&mut editor.picking)
        {
            self.state.cancel_click_picker();
        }
    }

    /// Closes the editor and gives back the control that opened it.
    pub(super) fn close_editor(&mut self) -> Option<NodeId> {
        let editor = self.editor.take()?;
        if editor.picking {
            self.state.cancel_click_picker();
        }
        Some(editor.opener)
    }

    /// Closes the editor of a rule when the rules changed since `before`: its place no longer
    /// names that rule, and Save would rewrite another. The editor of a new rule has no place
    /// to lose and stays.
    pub(super) fn close_stale_editor(&mut self, before: &[RuleRow]) {
        let on_a_rule = self
            .editor
            .as_ref()
            .is_some_and(|editor| editor.position.is_some());
        if on_a_rule && self.state.rows() != before {
            let opener = self.close_editor();
            self.focus_return = self.focus_return.take().or(opener);
        }
    }

    /// Closes the editor of a new rule whose save the session refused once the session holds
    /// that rule after all (the feedback line's retry saved the same edit): the draft is no
    /// longer pending, and Save would add the rule twice.
    pub(super) fn close_saved_editor(&mut self) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        if editor.position.is_some() || editor.error.is_none() {
            return;
        }
        let form = editor.form.clone();
        let Some(effect) = form.effect() else {
            return;
        };
        let Some(saved) = self.saved_row(&form.app, &form.condition(), effect, usize::MAX) else {
            return;
        };
        let opener = self.close_editor();
        self.focus_return = Some(saved).or(opener);
        self.announcement = Some(TextRef::new(tessera_i18n::ids::UI_RULES_SAVED));
    }

    /// Saves the rule the form describes and closes the editor. A save the session refused
    /// keeps the editor open with the fields as typed and the reason; the apply to the windows
    /// open now, which comes after, reports its refusal on the page.
    pub(super) fn save(&mut self) -> Vec<PageEffect> {
        let Some(editor) = self.editor.as_ref() else {
            return Vec::new();
        };
        let form = editor.form.clone();
        let Some(effect) = form.effect().filter(|_| form.can_save()) else {
            return Vec::new();
        };
        let condition = form.condition();
        // A new rule is added at the end, so the match nearest to the end is that rule.
        let near = editor.position.unwrap_or(usize::MAX);
        let behavior = RuleBehavior {
            open_in_main: form.open_in_main,
            sticky: form.sticky,
            open_fullscreen: form.open_fullscreen,
            float_placement: form.float_placement,
        };
        let asked = match editor.position {
            Some(place) => self.state.ask_replace_rule_with_behavior(
                place,
                &form.app,
                condition.clone(),
                effect.clone(),
                behavior,
            ),
            None => self.state.ask_add_rule_with_behavior(
                &form.app,
                condition.clone(),
                effect.clone(),
                behavior,
            ),
        };
        match asked {
            Ok(ask) => self.ask_rule(ask, move |page, outcome| {
                page.saved(outcome, &form, condition, effect, near)
            }),
            Err(failure) => {
                if let Some(editor) = self.editor.as_mut() {
                    editor.error = Some(save_failed(failure.message()));
                }
                Vec::new()
            }
        }
    }

    /// The session answered the save of the rule `form` describes.
    pub(super) fn saved(
        &mut self,
        outcome: &Result<(), ChangeFailure>,
        form: &RuleForm,
        condition: RuleCondition,
        effect: RuleEffect,
        near: usize,
    ) -> Vec<PageEffect> {
        if let Err(failure) = outcome {
            if let Some(editor) = self.editor.as_mut() {
                editor.error = Some(save_failed(failure.message()));
            }
            return Vec::new();
        }
        let reached = if form.apply_existing {
            self.state.matching_windows_count(&form.app, &condition)
        } else {
            0
        };
        let opener = self.close_editor();
        self.focus_return = self
            .saved_row(&form.app, &condition, effect.clone(), near)
            .or(opener);
        if reached == 0 {
            self.announcement = Some(TextRef::new(tessera_i18n::ids::UI_RULES_SAVED));
            return Vec::new();
        }
        let ask = self
            .state
            .ask_apply_to_open_windows(&form.app, condition, effect);
        self.ask_rule(ask, move |page, outcome| {
            if outcome.is_ok() {
                page.announcement = Some(
                    TextRef::new(tessera_i18n::ids::UI_RULES_SAVED_APPLIED)
                        .arg("count", TextArg::Count(i64::from(reached))),
                );
            }
            Vec::new()
        })
    }

    /// The button that makes a rule: where the focus goes when nothing better is left.
    pub(super) fn new_button(&self) -> NodeId {
        new_id(&page_id(&self.content()))
    }

    /// The row of the rule just saved: the one that names its application, condition and
    /// effect (a rule that floats and moves has a row for each, so either) and stands nearest
    /// to `near`.
    pub(super) fn saved_row(
        &self,
        app: &str,
        condition: &RuleCondition,
        effect: RuleEffect,
        near: usize,
    ) -> Option<NodeId> {
        let rows = self.state.rows();
        let app = app.trim();
        let place = (0..rows.len())
            .filter(|&place| {
                let row = &rows[place];
                row.app == app
                    && row.condition == *condition
                    && (matches!(effect, RuleEffect::Both(_)) || row.effect == effect)
            })
            .min_by_key(|&place| place.abs_diff(near))?;
        Some(row_node(&page_id(&self.content()), &rows, place))
    }
}

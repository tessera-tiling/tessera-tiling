// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor: its plan, its reach panel and the preview of the windows a rule reaches.

use tessera_i18n::FluentArgs;

use super::state::RulesState;
use crate::preferences::rule_form::{RuleEditorTexts, RuleForm};
use crate::preferences::*;

/// What the editor's preview says about the windows the rule reaches.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RulePreview {
    /// The headline: how many open windows the rule reaches.
    pub count_text: String,
    /// The line under the headline, when the rule reaches no open window.
    pub hint: Option<String>,
}
/// What the rule editor shows besides its fields.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleEditorPlan {
    /// The two groups of the one screen: when, then.
    pub groups: [String; 2],
    /// The caption of the exception box: what the rule does against the default.
    pub exception_label: String,
    /// The caption of the area box; `None` without areas, and then the box is not there.
    pub area_label: Option<String>,
    pub save_enabled: bool,
    /// Why saving is off, in words.
    pub save_description: Option<String>,
    /// Whether the button that picks a window by click is there.
    pub click_pick: bool,
    /// What the effect box does to the window, in the words of the default.
    pub effect_help: String,
    /// The pattern of a rule written by hand, which the editor shows and keeps; `None` for
    /// every other rule.
    pub regex: Option<String>,
}

/// What the reach panel of the editor says about the open windows the rule reaches.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleReach {
    /// The headline: the app to choose, or how many windows match.
    pub count: String,
    /// The line under it when the rule reaches no open window.
    pub hint: Option<String>,
    /// The titles of the windows it reaches.
    pub titles: Vec<String>,
}

/// What a refused or failed save leaves: the editor open, the fields as typed, the reason.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleSaveOutcome {
    pub keep_open: bool,
    pub form: RuleForm,
    pub error: Option<String>,
}

impl RuleSaveOutcome {
    pub fn of(form: &RuleForm, result: Result<(), ChangeFailure>) -> Self {
        Self {
            keep_open: result.is_err(),
            form: form.clone(),
            error: result.err().map(|failure| failure.message().to_owned()),
        }
    }
}
impl RulesState {
    /// A new rule opens with the exception ticked, on `app` when the reader came from a window.
    pub fn new_rule_form(app: Option<&str>) -> RuleForm {
        RuleForm {
            app: app.unwrap_or_default().to_owned(),
            ..RuleForm::default()
        }
    }

    /// What the editor shows for `form` besides its fields.
    pub fn editor_plan(&self, form: &RuleForm) -> RuleEditorPlan {
        let texts = RuleEditorTexts::new(&self.localizer);
        let save_description = form.save_reason().map(|reason| match reason {
            crate::preferences::rule_form::RuleSaveReason::Application => texts.needs_app.clone(),
            crate::preferences::rule_form::RuleSaveReason::Title => {
                self.localizer.text("ui-rule-editor-needs-title")
            }
            crate::preferences::rule_form::RuleSaveReason::Effect => {
                self.localizer.text("ui-rule-editor-needs-effect")
            }
        });
        RuleEditorPlan {
            groups: [texts.when, texts.then],
            exception_label: self.effect_label(RuleEffect::Float),
            area_label: self.lists_areas().then_some(texts.effect_area),
            save_enabled: form.can_save(),
            save_description,
            click_pick: self.has_click_picker(),
            effect_help: self.effect_help(),
            regex: form.kept_pattern.clone(),
        }
    }

    /// What the reach panel says about the open windows the rule `form` describes reaches.
    pub fn reach(&self, form: &RuleForm) -> RuleReach {
        let preview = self.rule_preview(&form.app, &form.condition());
        let untitled = self.localizer.text("ui-window-picker-no-title");
        RuleReach {
            count: preview.count_text,
            hint: preview.hint,
            titles: form.matching_titles(&self.open_window_choices(), &untitled),
        }
    }

    /// What the effect of the editor does to the window, in the words of the
    /// default the page shows.
    pub fn effect_help(&self) -> String {
        self.effect_help_text().resolve(&self.localizer)
    }

    /// The rule fields of the current floating rules with `small_window` (the switch and the
    /// size), so a change of the small-window rule never drops a rule.
    pub fn rule_fields(&self, small_window: (bool, u32)) -> RuleFields {
        floating_rule_fields(&self.model.borrow().floating, small_window)
    }

    /// The titles of the open windows the rule for `app` and `condition` reaches, a window
    /// without a title named as the catalog names it.
    pub fn matching_titles(&self, app: &str, condition: &RuleCondition) -> Vec<String> {
        let OpenWindows::Listed(windows) = (self.open_windows)() else {
            return Vec::new();
        };
        crate::preferences::rule_form::matching_titles(
            app,
            condition,
            &windows,
            &self.localizer.text("ui-window-picker-no-title"),
        )
    }

    /// Returns the count of open windows currently matching `app` and `condition`.
    pub fn matching_windows_count(&self, app: &str, condition: &RuleCondition) -> u32 {
        u32::try_from(self.matching_titles(app, condition).len()).unwrap_or(u32::MAX)
    }

    /// How the preview says that `count` windows are reached.
    pub fn preview_count_text(&self, count: u32) -> String {
        let mut args = FluentArgs::new();
        args.set("count", count);
        self.localizer
            .text_with("ui-rule-editor-preview-count", &args)
    }

    /// What the editor's preview says about the windows the rule for `app` and
    /// `condition` reaches: no application named yet, an application no open
    /// window matches, or the windows it reaches.
    pub fn rule_preview(&self, app: &str, condition: &RuleCondition) -> RulePreview {
        let app = app.trim();
        if app.is_empty() {
            return RulePreview {
                count_text: self.localizer.text("ui-rule-editor-preview-pick-app"),
                hint: None,
            };
        }
        let count = self.matching_windows_count(app, condition);
        RulePreview {
            count_text: self.preview_count_text(count),
            hint: (count == 0).then(|| self.localizer.text("ui-rule-editor-preview-future")),
        }
    }

    /// The areas the rule can send windows to: the first choice keeps the current one. At
    /// least `at_least` areas follow it, so an area the rule already names is always there.
    pub fn area_choices(&self, at_least: u32) -> Vec<String> {
        let model = self.model.borrow();
        let known = u32::try_from(model.workspace_layout_rows.len()).unwrap_or(u32::MAX);
        let mut labels = vec![self.localizer.text("ui-rule-editor-area-keep")];
        labels.extend(
            (0..known.max(at_least)).map(|area| model.workspace_name(&self.localizer, area)),
        );
        labels
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::rule_form::RuleTarget;
    use crate::view_model::pages::rules::test_support::*;

    #[test]
    fn rules_state_editor_is_one_step_and_save_is_off_until_an_effect_is_chosen() {
        let localizer = english();
        let state = state_over(model(&localizer), &localizer, Vec::new());
        let mut form = RulesState::new_rule_form(Some("org.mozilla.firefox"));
        assert!(form.floats, "a new rule opens with the exception ticked");
        let plan = state.editor_plan(&form);
        assert_eq!(
            plan.groups,
            [
                localizer.text("ui-rule-editor-when"),
                localizer.text("ui-rule-editor-then")
            ]
        );
        assert!(plan.save_enabled);
        assert_eq!(plan.save_description, None);

        form.floats = false;
        let plan = state.editor_plan(&form);
        assert!(!plan.save_enabled);
        assert_eq!(
            plan.save_description,
            Some(localizer.text("ui-rule-editor-needs-effect"))
        );
    }

    #[test]
    fn rules_state_editor_of_a_rule_written_by_hand_keeps_its_expression() {
        let localizer = english();
        let mut model = model(&localizer);
        model.floating.applications[0].window_titles = vec!["^Doc.*s$".to_owned()];
        let state = state_over(model, &localizer, Vec::new());
        let row = state.exception_rows()[0].clone();
        let form = RuleForm::from_rule(&row);
        assert_eq!(form.kept_pattern.as_deref(), Some("^Doc.*s$"));
        assert_eq!(state.editor_plan(&form).regex.as_deref(), Some("^Doc.*s$"));
        let change = form
            .save_change(RuleTarget::Edit {
                source: row.source,
                title_position: 0,
            })
            .expect("the form is complete");
        let PreferencesChange::ReplaceRule { condition, .. } = change else {
            panic!("the rule is replaced");
        };
        assert_eq!(
            condition,
            RuleCondition::Regex("^Doc.*s$".to_owned()),
            "the expression of the rule survives the change"
        );
    }

    #[test]
    fn rules_state_editor_says_what_the_effect_does_and_hides_click_pick_without_a_picker() {
        let localizer = english();
        let state = state_over(model(&localizer), &localizer, Vec::new());
        let plan = state.editor_plan(&RulesState::new_rule_form(Some("org.mozilla.firefox")));
        assert_eq!(plan.effect_help, state.effect_help());
        assert!(!plan.effect_help.is_empty());
        assert!(!plan.click_pick);
    }

    #[test]
    fn rules_state_texts_of_the_default_follow_set_blacklist() {
        let localizer = english();
        let state = state_over(model(&localizer), &localizer, Vec::new());
        for (blacklist, effect, help) in [
            (
                true,
                "ui-rules-effect-float",
                "ui-rule-editor-effect-float-help",
            ),
            (
                false,
                "ui-rules-effect-tile",
                "ui-rule-editor-effect-tile-help",
            ),
        ] {
            state.show(&PreferencesChange::SetFloatingIsBlacklist(blacklist));
            assert_eq!(state.is_blacklist(), blacklist);
            assert_eq!(state.exception_text().id, effect);
            assert_eq!(state.effect_help_text().id, help);
            assert_eq!(
                state.effect_help(),
                state.effect_help_text().resolve(&localizer)
            );
        }
    }

    #[test]
    fn rules_state_reach_asks_for_an_app_first_then_counts_the_windows() {
        let localizer = english();
        let state = state_over(model(&localizer), &localizer, vec![firefox()]);
        let reach = state.reach(&RulesState::new_rule_form(None));
        assert_eq!(
            reach.count,
            localizer.text("ui-rule-editor-preview-pick-app")
        );
        assert_eq!(reach.hint, None);
        assert!(reach.titles.is_empty());
        let reach = state.reach(&RulesState::new_rule_form(Some("org.mozilla.firefox")));
        assert_eq!(reach.count, state.preview_count_text(1));
        assert_eq!(reach.hint, None);
        assert_eq!(reach.titles, vec!["Mozilla Firefox".to_owned()]);
    }

    #[test]
    fn rules_state_reach_uses_identity_instead_of_instance() {
        let localizer = english();
        let mut window = firefox();
        window.app = "firefox-class".to_owned();
        window.instance = "org.mozilla.firefox".to_owned();
        window.identity = tessera_core::model::ApplicationIdentity::from_wm_class("firefox-class");
        let state = state_over(model(&localizer), &localizer, vec![window]);

        assert!(
            state
                .matching_titles("org.mozilla.firefox", &RuleCondition::App)
                .is_empty()
        );
    }

    #[test]
    fn rules_state_save_failure_keeps_the_editor_open_with_the_fields() {
        let form = RulesState::new_rule_form(Some("org.mozilla.firefox"));
        let refused = Err(ChangeFailure::Rejected("no".to_owned()));
        let outcome = RuleSaveOutcome::of(&form, refused);
        assert!(outcome.keep_open);
        assert_eq!(outcome.form, form, "the fields keep what was typed");
        assert_eq!(outcome.error.as_deref(), Some("no"));
        assert!(!RuleSaveOutcome::of(&form, Ok(())).keep_open);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! What a window rule asks of a window and what it does to it: the condition, the effect and the list the rule lives in.

use crate::preferences::*;

/// What a window rule asks of a window: which windows of the application it
/// reaches.
///
/// The title conditions are read back from the patterns the editors write
/// (`literal_title_text`); a pattern somebody wrote by hand is kept as it is.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RuleCondition {
    /// Every window of the application.
    App,
    /// A title that contains this text.
    TitleContains(String),
    /// A title equal to this text.
    TitleExact(String),
    /// A pattern the editors did not write; shown, never edited.
    Regex(String),
}

impl RuleCondition {
    /// The condition a saved title pattern stands for.
    pub fn from_pattern(pattern: &str) -> Self {
        match tessera_core::rules::literal_title_text(pattern) {
            Some((title, true)) => Self::TitleExact(title),
            Some((title, false)) => Self::TitleContains(title),
            None => Self::Regex(pattern.to_owned()),
        }
    }

    /// The pattern that saves `title` the way this condition matches: the
    /// whole title for [`Self::TitleExact`], any title that contains it
    /// otherwise.
    pub fn pattern_for(&self, title: &str) -> String {
        match self {
            Self::TitleExact(_) => tessera_core::rules::exact_title_pattern(title),
            _ => tessera_core::rules::literal_title_pattern(title),
        }
    }

    /// The title text an editor shows: empty when the condition names none.
    pub fn title_text(&self) -> &str {
        match self {
            Self::TitleContains(title) | Self::TitleExact(title) => title,
            Self::App | Self::Regex(_) => "",
        }
    }

    /// The title patterns this condition saves.
    pub fn titles(&self) -> Vec<String> {
        match self {
            Self::App => Vec::new(),
            Self::TitleContains(title) | Self::TitleExact(title) => vec![self.pattern_for(title)],
            Self::Regex(pattern) => vec![pattern.clone()],
        }
    }
}

/// What a window rule does to the windows it reaches.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RuleEffect {
    /// Keeps the window out of the tiling.
    Float,
    /// Opens the window on this workspace (counted from zero).
    Workspace(u32),
    /// Both: floats on this workspace.
    Both(u32),
}

/// The list a rule belongs to, and its position there.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RuleSource {
    /// The `index`-th rule of `floating`.
    Floating { index: usize },
    /// The `index`-th rule of `workspace-assignments`.
    Assignment { index: usize },
}

impl RuleSource {
    const ID_PREFIX: &str = "rules.";
    const ID_SUFFIX: &str = ".enabled";
    const INDEX_SEPARATOR: char = '-';

    fn kind(self) -> &'static str {
        match self {
            Self::Floating { .. } => "floating",
            Self::Assignment { .. } => "assignment",
        }
    }

    /// The id of the switch that turns the rule on or off, in the neutral descriptor page.
    pub fn enabled_control_id(self) -> String {
        let index = match self {
            Self::Floating { index } | Self::Assignment { index } => index,
        };
        format!(
            "{}{}{}{index}{}",
            Self::ID_PREFIX,
            self.kind(),
            Self::INDEX_SEPARATOR,
            Self::ID_SUFFIX
        )
    }

    /// The rule an [`enabled_control_id`](Self::enabled_control_id) names.
    pub fn from_enabled_control_id(id: &str) -> Option<Self> {
        let rest = id
            .strip_prefix(Self::ID_PREFIX)?
            .strip_suffix(Self::ID_SUFFIX)?;
        let (kind, index) = rest.rsplit_once(Self::INDEX_SEPARATOR)?;
        let index = index.parse().ok()?;
        [Self::Floating { index }, Self::Assignment { index }]
            .into_iter()
            .find(|source| source.kind() == kind)
    }
}

/// The parts of one rule row, as the list draws them apart: the application,
/// the condition in small letters, the tag that says the condition is a
/// regular expression, and the effect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleRowParts {
    /// The application the rule names, by the name the user knows it by.
    pub app: String,
    /// The id of the application the rule names: what the rule saves, and
    /// what the field of the editor takes.
    pub app_id: String,
    /// The condition, in the small letters under the application.
    pub condition: String,
    /// The tag that says the condition is a regular expression, when it is.
    pub regex_tag: Option<String>,
    /// The effect, as the pill of the row reads it.
    pub effect: String,
}

impl RulesState {
    /// The parts of the row of `row`, as the list draws them apart.
    pub fn row_parts(&self, row: &RuleRow) -> RuleRowParts {
        let condition = self.condition_label(&row.condition);
        RuleRowParts {
            app: self.app_display_name(&row.app),
            app_id: row.app.clone(),
            condition: self
                .localizer
                .text_with_pairs("ui-rules-row-condition", &[("condition", condition)]),
            regex_tag: matches!(row.condition, RuleCondition::Regex(_))
                .then(|| self.localizer.text("ui-rules-regex-tag")),
            effect: self.effect_label(row.effect),
        }
    }

    /// The rule as one name: the application and the condition it matches.
    pub fn rule_label(&self, row: &RuleRow) -> String {
        self.localizer.text_with_pairs(
            "ui-rules-card-detail",
            &[
                ("app", self.app_display_name(&row.app)),
                ("condition", self.condition_label(&row.condition)),
            ],
        )
    }

    /// The name the user knows the application by: the readable name the
    /// system gives it, or the id when it knows none.
    pub fn app_display_name(&self, app: &str) -> String {
        app_display_name(&self.open_window_choices(), app)
    }

    /// One rule as a sentence: the application, the windows it reaches and what it does.
    pub fn row_sentence(&self, row: &RuleRow) -> String {
        self.localizer.text_with_pairs(
            "ui-rules-row-sentence",
            &[
                ("app", self.app_display_name(&row.app)),
                ("condition", self.condition_label(&row.condition)),
                ("effect", self.effect_label(row.effect)),
            ],
        )
    }

    /// The accessible name of the row, with each part labelled in the active language.
    pub fn row_label(&self, row: &RuleRow) -> String {
        let name = self.localizer.text_with_pairs(
            "ui-rules-row-name",
            &[
                ("app", self.app_display_name(&row.app)),
                ("condition", self.condition_label(&row.condition)),
                ("effect", self.effect_label(row.effect)),
            ],
        );
        if row.enabled {
            name
        } else {
            self.localizer.text_with_pairs(
                "ui-rules-row-disabled",
                &[
                    ("sentence", name),
                    ("disabled", self.localizer.text("ui-rules-card-disabled")),
                ],
            )
        }
    }

    /// The accessible name of the switch of a rule: it says which state the rule is in.
    pub fn switch_label(&self, row: &RuleRow) -> String {
        rule_switch_label(&self.localizer, row)
    }

    pub fn condition_label(&self, condition: &RuleCondition) -> String {
        rule_condition_label(&self.localizer, condition)
    }

    /// A condition written as an expression, split around the expression: the words before it
    /// (in the small letters under the application) and the words after it, empty in a
    /// language that puts the expression last. The page draws the expression apart.
    pub fn regex_runs(&self) -> (String, String) {
        const MARK: &str = "\u{1}";
        let sentence = self.condition_label(&RuleCondition::Regex(MARK.to_owned()));
        let (before, after) = sentence.split_once(MARK).unwrap_or((&sentence, ""));
        (
            self.localizer.text_with_pairs(
                "ui-rules-row-condition",
                &[("condition", before.trim_end().to_owned())],
            ),
            after.trim_start().to_owned(),
        )
    }

    pub fn effect_label(&self, effect: RuleEffect) -> String {
        let model = self.model.borrow();
        rule_effect_label(&self.localizer, effect, model.floating.is_blacklist, |ws| {
            model.workspace_name(&self.localizer, ws)
        })
    }

    /// The name of area `workspace`, as the window cards and the editor say it.
    pub fn area_name(&self, workspace: u32) -> String {
        self.model
            .borrow()
            .workspace_name(&self.localizer, workspace)
    }

    /// The words a rule card says about what the rule does.
    pub fn card_badges(&self, row: &RuleRow) -> Vec<String> {
        crate::preferences::rule_form::card_badges(&self.localizer, &self.model.borrow(), row)
    }

    /// What a rule says under its application: which windows it reaches and what it does to
    /// them.
    pub fn row_detail(&self, row: &RuleRow) -> String {
        self.localizer.text_with_pairs(
            "ui-rules-row-detail",
            &[
                ("condition", self.condition_label(&row.condition)),
                ("effect", self.effect_label(row.effect)),
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::view_model::pages::rules::test_support::*;
    use tessera_i18n::{Localizer, shipped_locales};

    #[test]
    fn row_name_translates_and_interpolates_in_every_catalog() {
        for locale in shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let name = localizer.text_with_pairs(
                "ui-rules-row-name",
                &[
                    ("app", "Browser".to_owned()),
                    ("condition", "any window".to_owned()),
                    ("effect", "Float".to_owned()),
                ],
            );
            assert!(!name.contains("ui-rules-row-name"), "{locale}");
            assert!(name.contains("Browser"), "{locale}");
            assert!(name.contains("any window"), "{locale}");
            assert!(name.contains("Float"), "{locale}");
        }
    }

    #[test]
    fn rules_state_gives_a_row_its_app_condition_and_effect_apart() {
        let localizer = english();
        let mut model = model(&localizer);
        model.floating.applications[0].window_titles = vec!["^Doc.*s$".to_owned()];
        let state = state_over(model, &localizer, Vec::new());
        let groups = state.groups();
        for (group, rows) in groups
            .iter()
            .zip([state.area_rows(), state.exception_rows()])
        {
            for (line, row) in group.rows.iter().zip(rows) {
                assert_eq!(line.parts.app, state.app_display_name(&row.app));
                assert_eq!(line.parts.effect, state.effect_label(row.effect));
                assert!(!line.parts.condition.is_empty());
            }
        }
        // A rule written by hand says so, with a tag of its own.
        assert_eq!(
            groups[1].rows[0].parts.regex_tag,
            Some(localizer.text("ui-rules-regex-tag"))
        );
        assert!(!groups[0].rows.is_empty(), "the area rules are listed");
        assert!(
            groups[0]
                .rows
                .iter()
                .all(|row| row.parts.regex_tag.is_none())
        );
    }
}

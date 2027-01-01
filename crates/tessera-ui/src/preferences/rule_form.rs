// SPDX-License-Identifier: GPL-3.0-or-later
//! What a rule editor decides, for every provider: the form that describes a
//! rule (which window, how it matches, what it does), the change that saves it
//! and the preview of the open windows it reaches; and the removal of a rule
//! with the one undo that takes it back.
//!
//! The window of a provider draws the fields and reads the buttons; every
//! decision stays here, so two providers never word the same rule differently.

use tessera_core::model::{WindowRole, WorkspaceId};
use tessera_core::rules::{
    DestinationMonitor, DestinationWorkspace, RuleDestination, StableMonitor, WindowRule,
    literal_class_pattern,
};
use tessera_i18n::{FluentArgs, Localizer};
use tessera_settings::RemovedFloatingRule;

use super::{
    OpenWindowRow, PreferencesChange, PreferencesModel, RuleCondition, RuleEffect, RuleRow,
    RuleSource, rule_condition_label,
};

/// How a rule matches the windows of its application: every window, a title that contains a
/// text, or a title equal to a text.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum RuleMatch {
    #[default]
    App,
    TitleContains,
    TitleExact,
}

impl RuleMatch {
    /// Whether the match needs a title text.
    pub const fn by_title(self) -> bool {
        !matches!(self, Self::App)
    }
}

/// What the form saves: a rule of its own, or a new version of one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuleTarget {
    New,
    Edit {
        source: RuleSource,
        title_position: usize,
    },
}

/// Reason the workspace effect cannot be edited on this backend.
pub fn workspace_effect_unavailable(model: &PreferencesModel) -> Option<&str> {
    model.general.workspace_assignments_unsupported.as_deref()
}

/// Whether the Rules page lists the rules that say where a window opens: on a system that sends
/// windows to a workspace, and wherever one is saved, as for a monitor or out of the configuration
/// of another system.
pub(crate) fn lists_destination_rules(model: &PreferencesModel) -> bool {
    workspace_effect_unavailable(model).is_none() || !model.workspace_assignment_rows.is_empty()
}

/// The title of that list and its hint: a system that sends no window to a workspace still
/// chooses the monitor.
pub(crate) fn destination_list_words(
    model: &PreferencesModel,
) -> (tessera_i18n::Message, tessera_i18n::Message) {
    use tessera_i18n::ids;
    if workspace_effect_unavailable(model).is_none() {
        (ids::UI_RULES_AREA_TITLE, ids::UI_RULES_AREA_HINT)
    } else {
        (ids::UI_RULES_MONITOR_TITLE, ids::UI_RULES_MONITOR_HINT)
    }
}

/// The class field of an editor for a window of application `class`: the
/// literal pattern that matches that class and no other.
pub fn class_field_text(class: &str) -> String {
    literal_class_pattern(class)
}

/// What the fields of a rule editor hold.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleForm {
    /// The application class (a literal pattern).
    pub app: String,
    /// How the rule matches the windows of the application.
    pub match_by: RuleMatch,
    pub title: String,
    /// The area the rule sends windows to; `None` leaves the current workspace.
    pub area: Option<u32>,
    /// The monitor the rule sends windows to, or [`DestinationMonitor::Any`].
    pub monitor: DestinationMonitor,
    /// Connected monitor identities available to select in this form.
    pub monitor_choices: Vec<StableMonitor>,
    pub floats: bool,
    /// The pattern of an edited rule written by hand: saved back as it is,
    /// whatever the match choice, since the editors never rewrite it.
    pub kept_pattern: Option<String>,
    /// Give the saved rule to the windows already open. Not part of the saved rule.
    pub apply_existing: bool,
    /// Open matching tiled windows directly in the main pane.
    pub open_in_main: bool,
    /// Pin matching windows across all workspaces.
    pub sticky: bool,
    /// Open matching windows directly in fullscreen.
    pub open_fullscreen: bool,
    /// Optional initial floating geometry in work-area percentages.
    pub float_placement: Option<tessera_core::rules::FloatPlacement>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RuleSaveReason {
    Application,
    Title,
    Effect,
}

impl Default for RuleForm {
    /// A new rule is born leaving the windows it reaches floating: the
    /// "leave floating" box of the editor starts marked.
    fn default() -> Self {
        Self {
            app: String::new(),
            match_by: RuleMatch::App,
            title: String::new(),
            area: None,
            monitor: DestinationMonitor::Any,
            monitor_choices: Vec::new(),
            floats: true,
            kept_pattern: None,
            apply_existing: false,
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        }
    }
}

fn named_area(workspace: DestinationWorkspace) -> Option<u32> {
    match workspace {
        DestinationWorkspace::Current => None,
        DestinationWorkspace::Named(workspace) => Some(workspace.raw()),
    }
}

impl RuleForm {
    /// The form of an existing rule. A hand-written pattern is kept whole and
    /// saved back unchanged.
    pub fn from_rule(rule: &RuleRow) -> Self {
        let (match_by, title, kept_pattern) = match &rule.condition {
            RuleCondition::TitleContains(title) => (RuleMatch::TitleContains, title.clone(), None),
            RuleCondition::TitleExact(title) => (RuleMatch::TitleExact, title.clone(), None),
            RuleCondition::App => (RuleMatch::App, String::new(), None),
            RuleCondition::Regex(pattern) => (RuleMatch::App, String::new(), Some(pattern.clone())),
        };
        let (area, monitor, floats) = match rule.effect.clone() {
            RuleEffect::Float => (None, DestinationMonitor::Any, true),
            RuleEffect::Workspace(destination) => (
                named_area(destination.workspace),
                destination.monitor,
                false,
            ),
            RuleEffect::Both(destination) => {
                (named_area(destination.workspace), destination.monitor, true)
            }
        };

        Self {
            app: rule.app.clone(),
            match_by,
            title,
            area,
            monitor,
            monitor_choices: rule.monitor_choices.clone(),
            floats,
            open_in_main: rule.open_in_main,
            sticky: rule.sticky,
            open_fullscreen: rule.open_fullscreen,
            float_placement: rule.float_placement,
            kept_pattern,
            apply_existing: false,
        }
    }

    /// The form that names the window `row`: its class and its title.
    pub fn from_window(row: &OpenWindowRow) -> Self {
        Self {
            app: class_field_text(&row.app),
            title: row.title.clone().unwrap_or_default(),
            ..Self::default()
        }
    }

    /// Whether the form names an application.
    pub fn named(&self) -> bool {
        !self.app.trim().is_empty()
    }

    /// The condition the form describes.
    pub fn condition(&self) -> RuleCondition {
        if let Some(pattern) = &self.kept_pattern {
            return RuleCondition::Regex(pattern.clone());
        }
        match self.match_by {
            RuleMatch::App => RuleCondition::App,
            RuleMatch::TitleContains => RuleCondition::TitleContains(self.title.clone()),
            RuleMatch::TitleExact => RuleCondition::TitleExact(self.title.clone()),
        }
    }

    /// Whether the match needs a title text.
    pub fn by_title(&self) -> bool {
        self.match_by.by_title()
    }

    /// The destination represented by the workspace and monitor choices.
    pub fn destination(&self) -> RuleDestination {
        RuleDestination {
            workspace: self.area.map_or(DestinationWorkspace::Current, |area| {
                DestinationWorkspace::Named(WorkspaceId::new(area))
            }),
            monitor: self.monitor.clone(),
        }
    }

    /// Offers the selector with several monitors, or whenever a saved target must be kept visible.
    pub fn monitor_choice_offered(&self) -> bool {
        self.monitor_choices.len() > 1 || matches!(self.monitor, DestinationMonitor::Stable(_))
    }

    /// Index of the selected monitor choice after the leading Any option.
    pub fn monitor_choice_selected(&self) -> usize {
        match &self.monitor {
            DestinationMonitor::Any => 0,
            DestinationMonitor::Stable(selected) => self
                .monitor_choices
                .iter()
                .position(|monitor| monitor.key() == selected.key())
                .map_or(self.monitor_choices.len() + 1, |index| index + 1),
        }
    }

    /// The effect the form describes, when it describes one.
    pub fn effect(&self) -> Option<RuleEffect> {
        let destination = self.destination();
        match (self.floats, destination.has_effect()) {
            (true, true) => Some(RuleEffect::Both(destination)),
            (true, false) => Some(RuleEffect::Float),
            (false, true) => Some(RuleEffect::Workspace(destination)),
            (false, false) => None,
        }
    }

    /// Why the form is incomplete, checking application, title, then effect.
    pub(crate) fn save_reason(&self) -> Option<RuleSaveReason> {
        if !self.named() {
            Some(RuleSaveReason::Application)
        } else if self.by_title() && self.title.is_empty() {
            Some(RuleSaveReason::Title)
        } else if self.effect().is_none() {
            Some(RuleSaveReason::Effect)
        } else {
            None
        }
    }

    /// Whether the form can be saved.
    pub fn can_save(&self) -> bool {
        self.save_reason().is_none()
    }

    /// The change that saves the form, or `None` while it is incomplete.
    pub fn save_change(&self, target: RuleTarget) -> Option<PreferencesChange> {
        if !self.can_save() {
            return None;
        }
        let app = self.app.trim().to_owned();
        let (condition, effect) = (self.condition(), self.effect()?);

        Some(match target {
            RuleTarget::New => PreferencesChange::AddRule {
                app,
                condition,
                effect,
                open_in_main: self.open_in_main,
                sticky: self.sticky,
                open_fullscreen: self.open_fullscreen,
                float_placement: self.float_placement,
            },
            RuleTarget::Edit {
                source,
                title_position,
            } => PreferencesChange::ReplaceRule {
                source,
                title_position,
                app,
                condition,
                effect,
                open_in_main: self.open_in_main,
                sticky: self.sticky,
                open_fullscreen: self.open_fullscreen,
                float_placement: self.float_placement,
            },
        })
    }

    /// The change that gives the rule to the windows already open.
    pub fn apply_change(&self) -> Option<PreferencesChange> {
        Some(PreferencesChange::ApplyRuleToOpenWindows {
            app: self.app.trim().to_owned(),
            condition: self.condition(),
            effect: self.effect()?,
        })
    }

    /// The titles of the open `windows` the rule reaches; `untitled` stands for
    /// a window without a title. Empty while the form names no application.
    pub fn matching_titles(&self, windows: &[OpenWindowRow], untitled: &str) -> Vec<String> {
        matching_titles(&self.app, &self.condition(), windows, untitled)
    }
}

pub(crate) fn matching_titles(
    app: &str,
    condition: &RuleCondition,
    windows: &[OpenWindowRow],
    untitled: &str,
) -> Vec<String> {
    if app.trim().is_empty() {
        return Vec::new();
    }
    let Some(rule) = rule_for(app, condition) else {
        return Vec::new();
    };

    windows
        .iter()
        .filter(|window| rule_matches_row(&rule, window))
        .map(|window| window.title.clone().unwrap_or_else(|| untitled.to_owned()))
        .collect()
}

pub(crate) fn rule_for(app: &str, condition: &RuleCondition) -> Option<WindowRule> {
    let app = app.trim();
    (!app.is_empty()).then(|| WindowRule::with_titles(app.to_owned(), condition.titles()))
}

pub(crate) fn rule_matches_row(rule: &WindowRule, row: &OpenWindowRow) -> bool {
    rule.matches(&row.identity, WindowRole::Normal, row.title.as_deref())
}

/// The words of the one-screen rule editor, worded once for every provider.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleEditorTexts {
    /// Heads the fields that say which windows the rule reaches.
    pub when: String,
    /// Heads the fields that say what the rule does.
    pub then: String,
    /// Names the area choice of the effect.
    pub effect_area: String,
    /// Names the monitor choice of the destination.
    pub effect_monitor: String,
    /// Says that a rule needs an application.
    pub needs_app: String,
    /// Says why a rule written by hand as a regular expression keeps its expression.
    pub regex_note: String,
    /// Says what the application field takes.
    pub app_help: String,
    /// The example the application field shows.
    pub app_placeholder: String,
}

impl RuleEditorTexts {
    pub fn new(localizer: &Localizer) -> Self {
        Self {
            when: localizer.text("ui-rule-editor-when"),
            then: localizer.text("ui-rule-editor-then"),
            effect_area: localizer.text("ui-rule-editor-effect-area"),
            effect_monitor: localizer.text("ui-rule-editor-effect-monitor"),
            needs_app: localizer.text("ui-rule-editor-needs-app"),
            regex_note: localizer.text("ui-rule-editor-regex-note"),
            app_help: localizer.text("ui-rule-editor-app-help"),
            app_placeholder: localizer.text("ui-rule-editor-app-placeholder"),
        }
    }
}

/// What a rule card says under its application: the windows it reaches.
pub fn card_detail(localizer: &Localizer, rule: &RuleRow) -> String {
    let mut args = FluentArgs::new();
    args.set("app", rule.app.as_str());
    match &rule.condition {
        RuleCondition::App => localizer.text_with("ui-rules-card-all", &args),
        condition => {
            args.set("condition", rule_condition_label(localizer, condition));
            localizer.text_with("ui-rules-card-detail", &args)
        }
    }
}

/// The words a rule card says about what the rule does.
pub fn card_badges(localizer: &Localizer, model: &PreferencesModel, rule: &RuleRow) -> Vec<String> {
    let destination_badges = |destination: &RuleDestination| {
        let mut badges = Vec::new();
        match destination.workspace {
            DestinationWorkspace::Current => {
                badges.push(localizer.text("ui-rule-editor-current-workspace"));
            }
            DestinationWorkspace::Named(workspace) => {
                let mut args = FluentArgs::new();
                args.set("area", model.workspace_name(localizer, workspace.raw()));
                badges.push(localizer.text_with("ui-rules-badge-area", &args));
            }
        }
        if let DestinationMonitor::Stable(monitor) = &destination.monitor {
            let mut args = FluentArgs::new();
            args.set("monitor", monitor.name());
            badges.push(localizer.text_with("ui-rules-badge-monitor", &args));
        }
        badges
    };
    match &rule.effect {
        RuleEffect::Float => vec![localizer.text("ui-rules-badge-float")],
        RuleEffect::Workspace(destination) => destination_badges(destination),
        RuleEffect::Both(destination) => std::iter::once(localizer.text("ui-rules-badge-float"))
            .chain(destination_badges(destination))
            .collect(),
    }
}

/// What the one undo of the rules list puts back.
#[derive(Clone, Debug, PartialEq)]
pub enum RuleUndo {
    /// A whole floating rule.
    Rule(RemovedFloatingRule),
    /// A whole workspace assignment.
    Assignment {
        index: usize,
        row: super::WorkspaceAssignmentRow,
    },
    /// The titles a rule had before one of them was removed.
    Titles(RuleSource, Vec<String>),
}

impl RuleUndo {
    /// The change that puts the removal back, against the model as it is now.
    pub fn restore(&self, model: &PreferencesModel) -> PreferencesChange {
        match self {
            Self::Rule(removed) => PreferencesChange::RestoreFloatingRule {
                removed: removed.clone(),
            },
            Self::Assignment { index, row } => PreferencesChange::RestoreWorkspaceAssignment {
                index: *index,
                row: row.clone(),
            },
            Self::Titles(source, titles) => set_titles(model, *source, titles.clone()),
        }
    }
}

fn set_titles(
    model: &PreferencesModel,
    source: RuleSource,
    titles: Vec<String>,
) -> PreferencesChange {
    match source {
        RuleSource::Floating { index } => {
            PreferencesChange::SetFloatingRuleTitles { index, titles }
        }
        RuleSource::Assignment { index } => {
            let mut rows = model.workspace_assignment_rows.clone();
            if let Some(row) = rows.get_mut(index) {
                row.window_titles = titles;
            }
            PreferencesChange::SetWorkspaceAssignments(rows)
        }
    }
}

/// The change that removes the `position`-th row of the rules list, and the
/// undo that takes it back. A rule with several titles loses only that title; a
/// rule with one row goes whole. `None` for a position past the list.
pub fn removal(model: &PreferencesModel, position: usize) -> Option<(PreferencesChange, RuleUndo)> {
    let rules = model.rules();
    let row = rules.rows.get(position)?;
    let source = row.source;
    let siblings = rules
        .rows
        .iter()
        .filter(|other| other.source == source)
        .count();

    if siblings > 1 {
        let previous = match source {
            RuleSource::Floating { index } => model
                .floating
                .applications
                .get(index)?
                .window_titles
                .clone(),
            RuleSource::Assignment { index } => model
                .workspace_assignment_rows
                .get(index)?
                .window_titles
                .clone(),
        };
        let mut titles = previous.clone();
        titles.remove(rules.title_position(position));

        return Some((
            set_titles(model, source, titles),
            RuleUndo::Titles(source, previous),
        ));
    }

    Some(match source {
        RuleSource::Floating { index } => (
            PreferencesChange::RemoveFloatingRule { index },
            RuleUndo::Rule(RemovedFloatingRule {
                bundle: model.floating.applications.get(index)?.clone(),
                template: None,
                index,
            }),
        ),
        RuleSource::Assignment { index } => (
            PreferencesChange::RemoveWorkspaceAssignment { index },
            RuleUndo::Assignment {
                index,
                row: model.workspace_assignment_rows.get(index)?.clone(),
            },
        ),
    })
}

#[cfg(test)]
mod tests;

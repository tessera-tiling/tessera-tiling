// SPDX-License-Identifier: GPL-3.0-or-later
//! What the rules do to one open window, and the tester that shows it.

use tessera_core::rules::{
    DestinationMonitor, DestinationWorkspace, RuleDestination, StableMonitor,
};
use tessera_i18n::{FluentArgs, ids};

use super::state::RulesState;
use crate::preferences::labels::display_ordinal;
use crate::preferences::rule_form::{rule_for, rule_matches_row};
use crate::preferences::*;
use crate::toolkit::component::{TextArg, TextRef};

/// What decides that a window floats or joins the layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FloatCause {
    /// The exception at this position of [`RulesState::exception_rows`].
    Rule(usize),
    /// The window is small and small windows float.
    SmallWindow,
    /// No exception applies: the default for the other windows.
    Default,
}

/// What the rules do to one open window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleVerdict {
    pub floats: bool,
    pub cause: FloatCause,
    /// The composite destination and position of the rule that selects it.
    pub destination: Option<(RuleDestination, usize)>,
}
/// One line of the verdict: what the rules do to the window, and why.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerdictLine {
    /// What happens to the window.
    pub what: String,
    /// Why it happens.
    pub why: String,
}

/// The name the user knows `app` by: the readable name the system gives the first of
/// `windows` the rule `app` names, or the id when it knows none. A plain lowercase id
/// (`firefox`) gets a capital; an id with a shape of its own (`org.mozilla.firefox`,
/// `iTerm2`, a pattern) stays as written.
pub fn app_display_name(windows: &[OpenWindowRow], app: &str) -> String {
    let named = windows
        .iter()
        .find(|window| window_names_app(window, app))
        .and_then(OpenWindowRow::system_name);
    if let Some(name) = named {
        return name.to_owned();
    }
    let plain = app
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && app.starts_with(|c: char| c.is_ascii_lowercase());
    match app.split_at_checked(1) {
        Some((first, rest)) if plain => first.to_uppercase() + rest,
        _ => app.to_owned(),
    }
}

/// Whether the rule that names `app` names the application of `window`.
fn window_names_app(window: &OpenWindowRow, app: &str) -> bool {
    rule_for(app, &RuleCondition::App).is_some_and(|rule| rule_matches_row(&rule, window))
}

/// `place` and the monitor it is on, in the order of words of the language.
fn on_monitor(place: TextRef, monitor: &StableMonitor) -> TextRef {
    TextRef::new(ids::UI_RULES_EFFECT_ON_MONITOR)
        .arg("effect", TextArg::Text(place))
        .arg("monitor", TextArg::Data(monitor.name().to_owned()))
}

/// Whether `row` is on and reaches `window`: the same match the session makes.
fn row_reaches(row: &RuleRow, window: &OpenWindowRow) -> bool {
    row.enabled
        && rule_for(&row.app, &row.condition).is_some_and(|rule| rule_matches_row(&rule, window))
}
/// The control that tests an open window against the rules.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleTester {
    pub label: String,
    /// How each window it offers is named.
    pub names: Vec<String>,
    /// What each window's verdict says, line by line.
    pub verdicts: Vec<Vec<VerdictLine>>,
    /// Why there is nothing to choose from.
    pub note: Option<String>,
}

impl RuleTester {
    /// The lines that say what the rules do to the `index`-th window.
    pub fn verdict(&self, index: usize) -> Vec<VerdictLine> {
        self.verdicts.get(index).cloned().unwrap_or_default()
    }

    /// The window the tester shows: the one the reader tested last while it is still there,
    /// else the first, so the verdict is never blank while there is a window to test.
    pub fn shown(&self, tested: Option<usize>) -> Option<usize> {
        tested
            .filter(|index| *index < self.names.len())
            .or((!self.names.is_empty()).then_some(0))
    }
}

impl RulesState {
    /// What the rules do to `window`; `small` says it is below the small-window size.
    pub fn verdict(&self, window: &OpenWindowRow, small: bool) -> RuleVerdict {
        let model = self.model.borrow();
        let lists_areas = self.lists_areas();
        let destination =
            self.area_rows()
                .iter()
                .enumerate()
                .find_map(|(position, row)| match &row.effect {
                    RuleEffect::Workspace(destination)
                        if row_reaches(row, window)
                            && (lists_areas
                                || matches!(
                                    destination.monitor,
                                    DestinationMonitor::Stable(_)
                                )) =>
                    {
                        Some((destination.clone(), position))
                    }
                    _ => None,
                });
        let floating = &model.floating;
        let exception = self
            .exception_rows()
            .iter()
            .position(|row| row_reaches(row, window));
        let (floats, cause) = if let Some(position) = exception {
            (floating.is_blacklist, FloatCause::Rule(position))
        } else if small && floating.float_small_windows && floating.is_blacklist {
            (true, FloatCause::SmallWindow)
        } else {
            (!floating.is_blacklist, FloatCause::Default)
        };
        RuleVerdict {
            floats,
            cause,
            destination,
        }
    }

    /// The lines that say what the rules do to `window`: whether it floats and why, then
    /// where it opens (only when the session can open windows on an area).
    pub fn verdict_lines(&self, window: &OpenWindowRow, small: bool) -> Vec<String> {
        self.verdict_parts_of(window, small)
            .iter()
            .map(|line| format!("{} {}", line.what, line.why))
            .collect()
    }

    /// The caption of the picker that tests a window against the rules.
    pub fn test_label(&self) -> String {
        self.localizer.text("ui-rules-test-label")
    }

    /// The lines of the verdict, each in two parts: what the rules do to the
    /// window, and why they do it.
    pub fn verdict_parts(&self, window: &OpenWindowRow) -> Vec<VerdictLine> {
        self.verdict_parts_of(window, self.window_is_small(window))
    }

    /// The lines of the verdict, each in two parts, for a window the caller
    /// says is small or not.
    fn verdict_parts_of(&self, window: &OpenWindowRow, small: bool) -> Vec<VerdictLine> {
        let verdict = self.verdict(window, small);
        let model = self.model.borrow();
        let text =
            |id: &str, pairs: &[(&'static str, String)]| self.localizer.text_with_pairs(id, pairs);
        let cause = match verdict.cause {
            FloatCause::Rule(position) => {
                let rule = self
                    .exception_rows()
                    .get(position)
                    .map(|row| self.rule_label(row))
                    .unwrap_or_default();
                text("ui-rules-cause-rule", &[("rule", rule)])
            }
            FloatCause::SmallWindow => text(
                "ui-rules-cause-small",
                &[
                    ("size", model.floating.small_window_threshold.to_string()),
                    (
                        "unit",
                        self.localizer.text(
                            crate::preferences::length_unit_message_on(model.general.terms)
                                .as_str(),
                        ),
                    ),
                ],
            ),
            FloatCause::Default => self.localizer.text("ui-rules-cause-default"),
        };
        let what = if verdict.floats {
            "ui-rules-verdict-float"
        } else {
            "ui-rules-verdict-tile"
        };
        let mut lines = vec![VerdictLine {
            what: self.localizer.text(what),
            why: cause,
        }];
        lines.extend(
            self.destination_line(&verdict)
                .map(|(what, why)| VerdictLine {
                    what: what.resolve(&self.localizer),
                    why: why.resolve(&self.localizer),
                }),
        );
        lines
    }

    /// Where the tested window opens, and the rule that says so. `None` when no rule does on a
    /// system that sends no window to a workspace.
    pub(crate) fn destination_line(&self, verdict: &RuleVerdict) -> Option<(TextRef, TextRef)> {
        let areas = self.lists_areas();
        let Some((destination, place)) = &verdict.destination else {
            return areas.then(|| {
                (
                    TextRef::new(ids::UI_RULES_VERDICT_AREA_CURRENT),
                    TextRef::new(ids::UI_RULES_CAUSE_AREA_NONE),
                )
            });
        };
        let area = self.opened_area(destination).map(|area| {
            TextRef::new(ids::UI_RULES_VERDICT_AREA_OPEN).arg("area", TextArg::Data(area))
        });
        let what = match (area, &destination.monitor) {
            (area, DestinationMonitor::Any) => {
                area.unwrap_or_else(|| TextRef::new(ids::UI_RULES_VERDICT_AREA_CURRENT))
            }
            (None, DestinationMonitor::Stable(monitor)) => {
                TextRef::new(ids::UI_RULES_VERDICT_MONITOR_OPEN)
                    .arg("monitor", TextArg::Data(monitor.name().to_owned()))
            }
            (Some(area), DestinationMonitor::Stable(monitor)) => on_monitor(area, monitor),
        };
        let rule = self
            .area_rows()
            .get(*place)
            .map(|row| self.rule_label(row))
            .unwrap_or_default();
        let why = TextRef::new(if areas {
            ids::UI_RULES_CAUSE_AREA_RULE
        } else {
            ids::UI_RULES_CAUSE_MONITOR_RULE
        })
        .arg("position", TextArg::Count(display_ordinal(*place)))
        .arg("rule", TextArg::Data(rule));
        Some((what, why))
    }

    /// The name of the place a rule opens a window on, the end of the trail of its verdict.
    pub(crate) fn destination_name(&self, destination: &RuleDestination) -> TextRef {
        let area = self.opened_area(destination).map(TextRef::verbatim);
        match (area, &destination.monitor) {
            (area, DestinationMonitor::Any) => {
                area.unwrap_or_else(|| TextRef::new(ids::UI_RULE_EDITOR_CURRENT_WORKSPACE))
            }
            (None, DestinationMonitor::Stable(monitor)) => TextRef::verbatim(monitor.name()),
            (Some(area), DestinationMonitor::Stable(monitor)) => on_monitor(area, monitor),
        }
    }

    /// The workspace `destination` sends a window to, on a system that can.
    fn opened_area(&self, destination: &RuleDestination) -> Option<String> {
        match destination.workspace {
            DestinationWorkspace::Named(area) if self.lists_areas() => {
                Some(self.area_name(area.raw()))
            }
            _ => None,
        }
    }

    /// Whether the window is a small one: both its sides are below the limit
    /// the session uses for the small windows.
    pub fn window_is_small(&self, window: &OpenWindowRow) -> bool {
        let Some((width, height)) = window.size else {
            return false;
        };
        let threshold = self.model.borrow().floating.small_window_threshold;
        width < threshold && height < threshold
    }

    /// What the exceptions read once the default for the other windows is
    /// `is_blacklist`: how many of them there are, and what they say.
    pub fn default_flips_text(&self, is_blacklist: bool) -> String {
        let count = self.exception_rows().len();
        let model = self.model.borrow();
        let effect = rule_effect_label(&self.localizer, RuleEffect::Float, is_blacklist, |ws| {
            model.workspace_name(&self.localizer, ws)
        });
        let mut args = FluentArgs::new();
        args.set("count", count);
        args.set("effect", effect);
        self.localizer.text_with("ui-rules-default-flips", &args)
    }

    /// The one note under the two default choices: what the exceptions read with the choice in
    /// effect. `None` while there is no exception to read it.
    pub fn default_note(&self) -> Option<String> {
        let is_blacklist = self.model.borrow().floating.is_blacklist;
        (!self.exception_rows().is_empty()).then(|| self.default_flips_text(is_blacklist))
    }

    /// The tester evaluates size when the session reports it; windows without a reported size
    /// are not tested as small.
    pub fn tester(&self) -> RuleTester {
        let all = self.open_windows();
        let windows: Vec<&OpenWindowRow> = match &all {
            OpenWindows::Listed(rows) => rows.iter().filter(|row| !row.app.is_empty()).collect(),
            _ => Vec::new(),
        };
        RuleTester {
            label: self.test_label(),
            names: windows.iter().map(|row| self.window_label(row)).collect(),
            verdicts: windows.iter().map(|row| self.verdict_parts(row)).collect(),
            note: if windows.is_empty() {
                self.windows_note(&all)
            } else {
                None
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_model::pages::rules::test_support::*;

    #[test]
    fn rules_tester_matches_the_window_identity_not_its_display_value() {
        let mut window = firefox();
        window.app = "Desktop label".to_owned();
        let rule = RuleRow {
            app: "org.mozilla.firefox".to_owned(),
            condition: RuleCondition::App,
            effect: RuleEffect::Float,
            source: RuleSource::Floating { index: 0 },
            enabled: true,
            monitor_choices: Vec::new(),
            open_in_main: false,
            sticky: false,
            open_fullscreen: false,
            float_placement: None,
        };

        assert!(row_reaches(&rule, &window));
    }

    #[test]
    fn rules_state_default_note_shows_only_with_exceptions() {
        let localizer = english();
        let mut tile = model(&localizer);
        tile.floating.is_blacklist = false;
        let state = state_over(tile, &localizer, Vec::new());
        assert_eq!(state.default_note(), Some(state.default_flips_text(false)));
        state.show(&PreferencesChange::SetFloatingIsBlacklist(true));
        assert_eq!(
            state.default_note(),
            Some(state.default_flips_text(true)),
            "the note says what the choice in effect does to the exceptions"
        );
        // Without exceptions there is nothing to say.
        let mut empty = model(&localizer);
        empty.floating.applications.clear();
        let state = state_over(empty, &localizer, Vec::new());
        assert_eq!(state.default_note(), None);
    }

    #[test]
    fn rules_state_tester_shows_the_verdict_of_the_chosen_window() {
        let localizer = english();
        let state = state_over(model(&localizer), &localizer, vec![firefox()]);
        let tester = state.tester();
        assert_eq!(tester.label, localizer.text("ui-rules-test-label"));
        assert_eq!(tester.names, vec![state.window_label(&firefox())]);
        assert_eq!(tester.verdict(0), state.verdict_parts(&firefox()));
        assert_eq!(tester.verdict(5), Vec::<VerdictLine>::new());
        assert_eq!(tester.note, None);
        // Without a choice, the first window is the one tested.
        assert_eq!(tester.shown(None), Some(0));
        assert_eq!(tester.shown(Some(0)), Some(0));
        assert_eq!(
            tester.shown(Some(7)),
            Some(0),
            "a window that is gone is not chosen"
        );
    }

    #[test]
    fn rules_state_tester_without_windows_says_why() {
        let localizer = english();
        let state = state_over(model(&localizer), &localizer, Vec::new());
        let tester = state.tester();
        assert!(tester.names.is_empty());
        assert_eq!(tester.shown(None), None);
        assert_eq!(tester.shown(Some(1)), None);
        assert_eq!(tester.note, Some(localizer.text("ui-window-picker-empty")));
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the Rules page: one row per title, the plan that rewrites an edited row and the model that lists them.

use crate::preferences::labels::display_ordinal;
use crate::preferences::rule_form::{
    destination_list_words, lists_destination_rules, workspace_effect_unavailable,
};
use crate::preferences::*;
use crate::toolkit::component::{TextArg, TextRef};
/// What the entry of an edited row holds before the edit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HeldEntry {
    /// How many titles the entry holds.
    pub titles: usize,
    /// Whether the entry is on.
    pub enabled: bool,
    /// The app the entry names.
    pub app: String,
    /// The composite destination of an assignment; `None` for a floating entry.
    pub destination: Option<tessera_core::rules::RuleDestination>,
}

/// How an edited row rewrites its lists. The session and the preferences
/// model both apply this one plan, so the decision exists once.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReplacePlan {
    /// The entry keeps its place and extra fields and takes the new values.
    /// `sole`: the row is the whole entry, so its titles are replaced; else
    /// only the title at the row's position is.
    InPlace {
        sole: bool,
        app: String,
        titles: Vec<String>,
    },
    /// The row leaves its entry (the entry goes whole when `sole`, otherwise
    /// only the row's title) and joins the end of the list `effect` names.
    Move {
        sole: bool,
        app: String,
        titles: Vec<String>,
        enabled: bool,
        effect: RuleEffect,
    },
}

impl ReplacePlan {
    /// Plans the edit of a row of `source` held by `held`.
    pub fn new(
        held: &HeldEntry,
        source: RuleSource,
        app: &str,
        condition: &RuleCondition,
        effect: RuleEffect,
    ) -> Self {
        let app = app.trim().to_owned();
        let titles = condition.titles();
        let sole = held.titles <= 1;
        let same_destination = match (source, &effect) {
            (RuleSource::Assignment { .. }, RuleEffect::Workspace(destination)) => {
                held.destination.as_ref() == Some(destination)
            }
            _ => true,
        };
        let stays_in_list = matches!(
            (source, &effect),
            (RuleSource::Floating { .. }, RuleEffect::Float)
                | (RuleSource::Assignment { .. }, RuleEffect::Workspace(_))
        );
        // A row among several titles cannot take a new app in place: the app
        // belongs to the whole entry, so it leaves the entry instead.
        if stays_in_list && (sole || (!titles.is_empty() && same_destination && app == held.app)) {
            Self::InPlace { sole, app, titles }
        } else {
            Self::Move {
                sole,
                app,
                titles,
                enabled: held.enabled,
                effect,
            }
        }
    }
}

/// Extended behavior flags for a window rule.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RuleBehavior {
    pub open_in_main: bool,
    pub sticky: bool,
    pub open_fullscreen: bool,
    pub float_placement: Option<tessera_core::rules::FloatPlacement>,
}

/// One line of the rules page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleRow {
    /// The application the rule names.
    pub app: String,
    pub condition: RuleCondition,
    pub effect: RuleEffect,
    pub source: RuleSource,
    /// Connected monitor destinations available in the editor.
    pub monitor_choices: Vec<tessera_core::rules::StableMonitor>,
    /// Whether the rule applies to new windows.
    pub enabled: bool,
    /// Open matching tiled windows directly in the main pane.
    pub open_in_main: bool,
    /// Pin matching windows across all workspaces.
    pub sticky: bool,
    /// Open matching windows directly in fullscreen.
    pub open_fullscreen: bool,
    /// Optional initial floating geometry in work-area percentages.
    pub float_placement: Option<tessera_core::rules::FloatPlacement>,
}

/// Every window rule as one list: a view over `floating` and
/// `workspace-assignments`, which stay where the configuration keeps them.
///
/// A rule with several titles is one row per title, all of the same source.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RulesPaneModel {
    pub rows: Vec<RuleRow>,
}

impl RulesPaneModel {
    /// The floating rules, then the workspace assignments, in the order the
    /// configuration holds them.
    pub fn from_parts(
        floating: &FloatingPaneModel,
        assignments: &[crate::preferences::WorkspaceAssignmentRow],
        monitor_choices: &[tessera_core::rules::StableMonitor],
    ) -> Self {
        let floating = floating
            .applications
            .iter()
            .enumerate()
            .flat_map(|(index, bundle)| {
                rows_of(
                    &bundle.bundle_id,
                    &bundle.window_titles,
                    RuleEffect::Float,
                    RuleSource::Floating { index },
                    bundle.enabled,
                    RuleBehavior {
                        open_in_main: bundle.open_in_main,
                        sticky: bundle.sticky,
                        open_fullscreen: bundle.open_fullscreen,
                        float_placement: bundle.float_placement,
                    },
                    monitor_choices,
                )
            });
        let assigned = assignments.iter().enumerate().flat_map(|(index, row)| {
            rows_of(
                &row.id,
                &row.window_titles,
                RuleEffect::Workspace(row.destination.clone()),
                RuleSource::Assignment { index },
                row.enabled,
                RuleBehavior::default(),
                monitor_choices,
            )
        });

        Self {
            rows: floating.chain(assigned).collect(),
        }
    }

    /// Which of the titles of its source the `row`-th row stands for.
    pub fn title_position(&self, row: usize) -> usize {
        let source = self.rows[row].source;
        self.rows[..row]
            .iter()
            .filter(|earlier| earlier.source == source)
            .count()
    }
}

fn rows_of(
    app: &str,
    titles: &[String],
    effect: RuleEffect,
    source: RuleSource,
    enabled: bool,
    behavior: RuleBehavior,
    monitor_choices: &[tessera_core::rules::StableMonitor],
) -> Vec<RuleRow> {
    let conditions: Vec<RuleCondition> = if titles.is_empty() {
        vec![RuleCondition::App]
    } else {
        titles
            .iter()
            .map(|title| RuleCondition::from_pattern(title))
            .collect()
    };

    conditions
        .into_iter()
        .map(|condition| RuleRow {
            app: app.to_owned(),
            condition,
            effect: effect.clone(),
            source,
            monitor_choices: monitor_choices.to_vec(),
            enabled,
            open_in_main: behavior.open_in_main,
            sticky: behavior.sticky,
            open_fullscreen: behavior.open_fullscreen,
            float_placement: behavior.float_placement,
        })
        .collect()
}

/// A button that moves an area rule one place; `enabled` is whether it can act now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MoveOffer {
    /// The accessible name of the button.
    pub label: String,
    pub enabled: bool,
}

/// One rule of a list: its sentence is the accessible name of the row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleLine {
    pub name: String,
    pub app: String,
    /// The accessible name of the switch that ends the row: it says which state the rule is in.
    pub switch: String,
    /// The parts the row is drawn in.
    pub parts: RuleRowParts,
    /// Position among all the rules, which Edit and Remove address.
    pub position: usize,
    pub source: RuleSource,
    pub enabled: bool,
    /// The move-earlier and move-later offers of an area rule; `None` for an exception, which
    /// has no order.
    pub order: Option<[MoveOffer; 2]>,
}

impl RuleLine {
    /// A rule that is off is drawn faded.
    pub fn dimmed(&self) -> bool {
        !self.enabled
    }
}

/// What an empty list says in place of its rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleEmpty {
    pub title: String,
    pub hint: String,
    /// The button that starts the first rule; only the exceptions have it.
    pub action: Option<String>,
}

/// One list of the Rules page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleGroup {
    pub title: String,
    pub hint: String,
    pub rows: Vec<RuleLine>,
    /// Shown while there is no rule in the list.
    pub empty: Option<RuleEmpty>,
}

/// One run of a sentence that draws some words as key caps.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Segment {
    Text(String),
    /// A key, as the toolkit draws a key cap; the glyph is not translated.
    Key(String),
}

/// An arrow key that moves the focused area rule. The toolkit decodes its key event; which
/// way each arrow goes is decided here, beside the hint that says so ([`RulesState::order_hint`]).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrderArrow {
    Up,
    Down,
}

impl OrderArrow {
    /// The shortcut sequence that triggers this arrow in a window.
    pub const fn shortcut_sequence(self) -> &'static str {
        match self {
            Self::Up => "Alt+Up",
            Self::Down => "Alt+Down",
        }
    }

    /// `Alt`+`↑` moves the rule earlier, `Alt`+`↓` later.
    pub fn moves_earlier(self) -> bool {
        self == Self::Up
    }
}

impl RulesState {
    /// The name of the button that moves `row`'s rule one place earlier or later.
    pub fn move_label(&self, row: &RuleRow, earlier: bool) -> String {
        let id = if earlier {
            "ui-rules-move-earlier"
        } else {
            "ui-rules-move-later"
        };
        self.localizer
            .text_with_pairs(id, &[("rule", self.row_sentence(row))])
    }

    /// The announcement after a move: `row` and its new `place` in its list, counted from 0.
    pub fn moved_message(&self, row: &RuleRow, place: usize) -> TextRef {
        TextRef::new(if self.lists_areas() {
            tessera_i18n::ids::UI_RULES_ORDER_MOVED
        } else {
            tessera_i18n::ids::UI_RULES_ORDER_MOVED_MONITOR
        })
        .arg("rule", TextArg::Data(self.row_sentence(row)))
        .arg("position", TextArg::Count(display_ordinal(place)))
    }

    /// Whether the system has areas: it can send a window to a workspace.
    pub fn lists_areas(&self) -> bool {
        workspace_effect_unavailable(&self.model.borrow()).is_none()
    }

    /// Whether the page shows the list of [`Self::area_rows`].
    pub fn shows_area_list(&self) -> bool {
        lists_destination_rules(&self.model.borrow())
    }

    /// The title of that list and the first sentence under it.
    pub(crate) fn area_list_words(&self) -> (tessera_i18n::Message, tessera_i18n::Message) {
        destination_list_words(&self.model.borrow())
    }

    /// Why the system leaves the workspace of `row` alone; `None` when it does not, or the rule
    /// names none.
    pub(crate) fn idle_workspace_reason(&self, row: &RuleRow) -> Option<String> {
        let (RuleEffect::Workspace(to) | RuleEffect::Both(to)) = &row.effect else {
            return None;
        };
        matches!(
            to.workspace,
            tessera_core::rules::DestinationWorkspace::Named(_)
        )
        .then(|| self.workspace_effect_reason())
        .flatten()
    }

    pub(crate) fn workspace_effect_reason(&self) -> Option<String> {
        workspace_effect_unavailable(&self.model.borrow()).map(str::to_owned)
    }

    pub(crate) fn monitor_alias(&self, key: &str) -> Option<Option<String>> {
        self.model.borrow().rule_monitor_aliases.get(key).cloned()
    }

    /// The lists of the page: the area rules, when it shows them, then the exceptions.
    pub fn groups(&self) -> Vec<RuleGroup> {
        let (mut areas, mut exceptions) = (Vec::new(), Vec::new());
        for (position, row) in self.rows().into_iter().enumerate() {
            let line = RuleLine {
                name: self.row_label(&row),
                app: row.app.clone(),
                switch: self.switch_label(&row),
                parts: self.row_parts(&row),
                position,
                source: row.source,
                enabled: row.enabled,
                order: self.area_index(&row).map(|index| {
                    [true, false].map(|earlier| MoveOffer {
                        label: self.move_label(&row, earlier),
                        enabled: self.can_move_area_rule(index, earlier),
                    })
                }),
            };
            match row.source {
                RuleSource::Assignment { .. } => areas.push(line),
                RuleSource::Floating { .. } => exceptions.push(line),
            }
        }
        let mut groups = Vec::new();
        if self.shows_area_list() {
            let (name, about) = self.area_list_words();
            let (title, hint) = self.area_empty_text();
            groups.push(RuleGroup {
                title: name.text(&self.localizer),
                hint: about.text(&self.localizer),
                empty: areas.is_empty().then_some(RuleEmpty {
                    title,
                    hint,
                    action: None,
                }),
                rows: areas,
            });
        }
        let (title, hint) = self.exceptions_empty_text();
        groups.push(RuleGroup {
            title: self.localizer.text("ui-rules-exceptions-title"),
            hint: self.exceptions_hint(),
            empty: exceptions.is_empty().then(|| RuleEmpty {
                title,
                hint,
                action: Some(self.localizer.text("ui-rules-empty-action")),
            }),
            rows: exceptions,
        });
        groups
    }

    /// How to change the order, as one sentence in reading order: words and key caps. The
    /// locale composes the sentence (`ui-rules-order-hint`); the caps are placeholders that
    /// are cut back out here, so word order and joiners stay the locale's.
    pub fn order_hint(&self) -> Vec<Segment> {
        const CAPS: [char; 3] = ['\u{E000}', '\u{E001}', '\u{E002}'];
        let caps = [
            crate::preferences::shortcuts::base_key_text(
                tessera_i18n::BASE_KEYS[1].1,
                self.model.borrow().general.terms.modifier_names,
            )
            .resolve(&self.localizer),
            crate::preferences::shortcuts::KEY_UP.to_owned(),
            crate::preferences::shortcuts::KEY_DOWN.to_owned(),
        ];
        let sentence = self.localizer.text_with_pairs(
            "ui-rules-order-hint",
            &[
                ("alt", CAPS[0].to_string()),
                ("up", CAPS[1].to_string()),
                ("down", CAPS[2].to_string()),
            ],
        );
        let mut hint = vec![Segment::Text(
            self.area_list_words().1.text(&self.localizer),
        )];
        let mut word = String::new();
        for c in sentence.chars() {
            if let Some(cap) = CAPS.iter().position(|&marker| marker == c) {
                if !word.is_empty() {
                    hint.push(Segment::Text(std::mem::take(&mut word)));
                }
                hint.push(Segment::Key(caps[cap].clone()));
            } else {
                word.push(c);
            }
        }
        if !word.is_empty() {
            hint.push(Segment::Text(word));
        }
        hint
    }

    /// Title and hint of the empty list of area rules.
    pub fn area_empty_text(&self) -> (String, String) {
        (
            self.localizer.text("ui-rules-area-empty-title"),
            self.localizer.text("ui-rules-area-empty-hint"),
        )
    }

    /// Title and hint of the empty list of exceptions.
    pub fn exceptions_empty_text(&self) -> (String, String) {
        (
            self.localizer.text("ui-rules-exceptions-empty-title"),
            self.localizer.text("ui-rules-exceptions-empty-hint"),
        )
    }

    /// The hint of the exceptions group: what an exception is, and what it
    /// says today.
    pub fn exceptions_hint(&self) -> String {
        let model = self.model.borrow();
        let effect = rule_effect_label(
            &self.localizer,
            RuleEffect::Float,
            model.floating.is_blacklist,
            |ws| model.workspace_name(&self.localizer, ws),
        );
        format!(
            "{} {}",
            self.localizer.text("ui-rules-exceptions-hint"),
            self.localizer
                .text_with_pairs("ui-rules-exceptions-today", &[("effect", effect)])
        )
    }
}

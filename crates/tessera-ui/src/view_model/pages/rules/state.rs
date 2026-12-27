// SPDX-License-Identifier: GPL-3.0-or-later
//! The state machine of the Rules page: the rows it lists, and the edits, removals and undo it sends.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;

use crate::preferences::rule_form::{RuleUndo, removal};
use crate::preferences::*;
use crate::toolkit::component::TextRef;
use crate::view_model::pages::rules::row::RuleBehavior;

mod asks;
mod settle;

/// State machine and logic for the Rules page and two-step rule editor.
pub struct RulesState {
    pub(super) model: Rc<RefCell<PreferencesModel>>,
    pub(super) localizer: Rc<Localizer>,
    pub(super) open_windows: Rc<dyn Fn() -> OpenWindows>,
    pub(super) click_picker: Option<Rc<dyn WindowPicker>>,
    pub(super) undo: RefCell<Option<RuleUndo>>,
    /// A removal the session could not write, waiting for the host's retry.
    pending: RefCell<Option<PendingRemoval>>,
    pub(super) last_error: RefCell<Option<String>>,
}

/// A removal the session could not write: the host's retry writes it later, and the undo
/// is recorded when the session holds it.
struct PendingRemoval {
    undo: RuleUndo,
    /// The rules the session holds once the removal is written.
    expected: Rules,
}

/// A change of the rules that waits for the answer of the session: [`RulesState::settle`]
/// brings the model of the page to what the answer says.
pub struct RuleAsk {
    /// The change to send to the session.
    pub change: PreferencesChange,
    then: Then,
}

/// What the model does once the session answered.
enum Then {
    MoveArea { index: usize, to: usize },
    Remove { undo: RuleUndo, expected: Rules },
    SetEnabled { source: RuleSource, enabled: bool },
    Undo { undo: RuleUndo },
    Add,
    Replace,
    Applied,
}

/// The rules the session holds: the floating rules and the workspace assignments.
#[derive(Clone, Debug, PartialEq)]
struct Rules {
    floating: Vec<FloatingBundle>,
    workspace: Vec<WorkspaceAssignmentRow>,
}

impl Rules {
    fn of(model: &PreferencesModel) -> Self {
        Self {
            floating: model.floating.applications.clone(),
            workspace: model.workspace_assignment_rows.clone(),
        }
    }

    /// The change as the rules hold it.
    fn apply(&mut self, change: &PreferencesChange) {
        match change {
            PreferencesChange::RemoveFloatingRule { index } => {
                self.floating.remove(*index);
            }
            PreferencesChange::RemoveWorkspaceAssignment { index } => {
                self.workspace.remove(*index);
            }
            PreferencesChange::RestoreFloatingRule { removed } => {
                let at = removed.index.min(self.floating.len());
                self.floating.insert(at, removed.bundle.clone());
            }
            PreferencesChange::RestoreWorkspaceAssignment { index, row } => {
                let at = (*index).min(self.workspace.len());
                self.workspace.insert(at, row.clone());
            }
            PreferencesChange::SetFloatingRuleTitles { index, titles } => {
                if let Some(app) = self.floating.get_mut(*index) {
                    app.window_titles = titles.clone();
                }
            }
            PreferencesChange::SetWorkspaceAssignments(rows) => {
                self.workspace = rows.clone();
            }
            _ => {}
        }
    }
}

impl RulesState {
    pub fn new(
        model: PreferencesModel,
        localizer: Rc<Localizer>,
        open_windows: Rc<dyn Fn() -> OpenWindows>,
        click_picker: Option<Rc<dyn WindowPicker>>,
    ) -> Self {
        Self {
            model: Rc::new(RefCell::new(model)),
            localizer,
            open_windows,
            click_picker,
            undo: RefCell::new(None),
            pending: RefCell::new(None),
            last_error: RefCell::new(None),
        }
    }

    /// Words every text the state builds from now on in `localizer`.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.localizer = localizer;
    }

    pub fn rows(&self) -> Vec<RuleRow> {
        self.model.borrow().rules().rows
    }

    pub(crate) fn area_order(&self) -> std::cell::Ref<'_, [WorkspaceAssignmentRow]> {
        std::cell::Ref::map(self.model.borrow(), |model| {
            model.workspace_assignment_rows.as_slice()
        })
    }

    /// The rules that open a window on an area, in the order they are tried.
    pub fn area_rows(&self) -> Vec<RuleRow> {
        self.rows_from(|source| matches!(source, RuleSource::Assignment { .. }))
    }

    /// The rules that do the opposite of the default for the other windows.
    pub fn exception_rows(&self) -> Vec<RuleRow> {
        self.rows_from(|source| matches!(source, RuleSource::Floating { .. }))
    }

    fn rows_from(&self, keep: impl Fn(RuleSource) -> bool) -> Vec<RuleRow> {
        let mut rows = self.rows();
        rows.retain(|row| keep(row.source));
        rows
    }

    /// Whether the area rule at `index` is shadowed by an earlier enabled area rule
    /// matching the same application (without a title filter or with the same title filter).
    pub fn is_area_rule_shadowed(&self, index: usize) -> bool {
        let model = self.model.borrow();
        let Some(target) = model.workspace_assignment_rows.get(index) else {
            return false;
        };
        if !target.enabled {
            return false;
        }
        model.workspace_assignment_rows[..index]
            .iter()
            .any(|earlier| {
                earlier.enabled
                    && earlier.id.eq_ignore_ascii_case(&target.id)
                    && (earlier.window_titles.is_empty()
                        || earlier.window_titles == target.window_titles)
            })
    }

    /// Position of the row's entry in `workspace-assignments`; `None` for an exception.
    pub fn area_index(&self, row: &RuleRow) -> Option<usize> {
        match row.source {
            RuleSource::Assignment { index } => Some(index),
            RuleSource::Floating { .. } => None,
        }
    }

    /// Whether the area rule at `index` can go one place earlier (`earlier`) or later.
    pub fn can_move_area_rule(&self, index: usize, earlier: bool) -> bool {
        let len = self.model.borrow().workspace_assignment_rows.len();
        if earlier {
            index > 0 && index < len
        } else {
            index + 1 < len
        }
    }

    pub fn has_undo(&self) -> bool {
        self.undo.borrow().is_some()
    }

    /// Discards the undo after its notice expires.
    pub fn forget_undo(&self) {
        self.undo.borrow_mut().take();
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.borrow().clone()
    }

    /// The change as the page's own model holds it.
    fn apply(&self, change: &PreferencesChange) {
        let mut model = self.model.borrow_mut();
        let mut rules = Rules {
            floating: std::mem::take(&mut model.floating.applications),
            workspace: std::mem::take(&mut model.workspace_assignment_rows),
        };
        rules.apply(change);
        model.floating.applications = rules.floating;
        model.workspace_assignment_rows = rules.workspace;
    }

    /// Puts the rules back as they were.
    fn set_rules(&self, rules: Rules) {
        let mut model = self.model.borrow_mut();
        model.floating.applications = rules.floating;
        model.workspace_assignment_rows = rules.workspace;
    }

    /// Whether the default is to organize windows and let the listed exceptions float.
    pub fn is_blacklist(&self) -> bool {
        self.model.borrow().floating.is_blacklist
    }

    /// What an exception does to a window: the catalog id follows the default for the others.
    pub fn exception_text(&self) -> TextRef {
        rule_exception_text(self.is_blacklist())
    }

    /// What the effect of the editor does to the window, in the words of the default.
    pub fn effect_help_text(&self) -> TextRef {
        TextRef::new(if self.is_blacklist() {
            tessera_i18n::ids::UI_RULE_EDITOR_EFFECT_FLOAT_HELP
        } else {
            tessera_i18n::ids::UI_RULE_EDITOR_EFFECT_TILE_HELP
        })
    }

    /// The page shows the value `change` sets: the session took it, or could not write it.
    pub fn show(&self, change: &PreferencesChange) {
        capture::keep(&mut self.model.borrow_mut(), change);
    }

    /// Reads the confirmed model again: the rules the session holds now, whoever changed them.
    ///
    /// A removal the session could not write is applied when the session holds it: the host's
    /// retry wrote it, and the undo of that removal is on offer from now on.
    pub fn refresh(&self, model: PreferencesModel) {
        let pending = self.pending.borrow_mut().take();
        if let Some(pending) = pending {
            if Rules::of(&model) == pending.expected {
                *self.undo.borrow_mut() = Some(pending.undo);
            } else {
                *self.pending.borrow_mut() = Some(pending);
            }
        }
        *self.model.borrow_mut() = model;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_model::pages::rules::test_support::*;

    #[test]
    fn rules_state_moves_an_area_rule_once_the_session_accepts() {
        let localizer = english();
        let state = state_over(model(&localizer), &localizer, Vec::new());
        let row = state.area_rows()[0].clone();
        let ask = state.ask_move_area_rule(0, false).expect("room to move");
        assert_eq!(
            ask.change,
            PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 }
        );
        assert_eq!(
            state.area_rows()[0].app,
            row.app,
            "the order waits for the answer"
        );
        state.settle(ask, &Ok(())).expect("accepted");
        assert_eq!(
            state.area_rows()[1].app,
            row.app,
            "the focus follows the rule"
        );
        assert!(
            state.ask_move_area_rule(1, false).is_none(),
            "the last rule stays last"
        );
    }

    #[test]
    fn rules_state_a_refused_move_leaves_the_order() {
        let localizer = english();
        let state = state_over(model(&localizer), &localizer, Vec::new());
        let before = state.area_rows();
        let ask = state.ask_move_area_rule(0, false).expect("room to move");
        let refusal = state
            .settle(ask, &Err(ChangeFailure::Rejected("no".to_owned())))
            .expect_err("refused");
        assert_eq!(refusal.message(), "no");
        assert_eq!(state.area_rows(), before);
    }
}

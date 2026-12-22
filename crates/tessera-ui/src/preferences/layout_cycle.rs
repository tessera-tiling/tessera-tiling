// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the layout gallery of the Layouts page, without any widget of the toolkit: the
//! cycle the cycle commands step through, the layout in use, the one the preview
//! shows, and what a press on a card does. The change a press asks for goes out
//! through the `emit` the caller passes (the window's `Context::emit`), a refusal
//! puts the cycle back the way it was, and the add and remove edits are the
//! shared `cycle_toggled` of `tessera-ui`.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use super::{
    PreferencesChange, PreferencesModel, cycle_toggled, layout_label, workspace_display_name,
};
use crate::ChangeFailure;
use crate::toolkit::component::{TextArg, TextRef, monitor_label};
use crate::view_model::pages::layouts::used_places;

/// An edit of the cycle that waits for the answer of the session: the state changes only
/// when [`CycleState::accept`] hears that the session took it.
#[derive(Clone, Debug, PartialEq)]
pub struct CycleAsk {
    /// The change to send to the session.
    pub change: PreferencesChange,
    next: Next,
    select: Option<usize>,
    fallback: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Next {
    Cycle(Vec<LayoutId>),
    Active {
        id: LayoutId,
        shown: Option<LayoutId>,
    },
}

/// What an edit left: the card to select, and the reason when it was refused.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct CycleEdit {
    /// The position of the card the gallery selects afterwards.
    pub select: Option<usize>,
    /// The localized reason the edit was refused, shown under the gallery.
    pub error: Option<String>,
}

/// One workspace and the layout it uses, for "In use in".
#[derive(Clone, Debug, Eq, PartialEq)]
struct Area {
    workspace: u32,
    name: String,
    layout: LayoutId,
}

/// Live state of the Layouts gallery.
#[derive(Clone, Debug)]
pub struct CycleState {
    cycle: Vec<LayoutId>,
    active: LayoutId,
    shown: LayoutId,
    per_workspace: bool,
    active_workspace: u32,
    areas: Vec<Area>,
    focused_monitor: Option<String>,
    /// The cycle the session held when the page last read it.
    confirmed: Vec<LayoutId>,
    sample_windows: u32,
    /// Where each layout is in use, as the places a reader names them (an area, a monitor, an
    /// area on a monitor), in the order of the table "Where to use".
    places: Vec<(LayoutId, String)>,
}

/// The sample windows the preview draws unless the stepper says otherwise, and the fewest and
/// the most the stepper offers.
pub const SAMPLE_WINDOWS_DEFAULT: u32 = 4;
pub const SAMPLE_WINDOWS_MIN: u32 = 1;
pub const SAMPLE_WINDOWS_MAX: u32 = 6;

impl CycleAsk {
    /// What an edit leaves when the session refused it: the old state, the card to select and
    /// the reason.
    #[must_use]
    pub fn refused(&self, failure: &ChangeFailure) -> CycleEdit {
        CycleEdit {
            select: self.fallback,
            error: Some(failure.message().to_owned()),
        }
    }
}

impl CycleState {
    pub fn new(model: &PreferencesModel, localizer: &Localizer) -> Self {
        let cycle = if model.layouts.active_cycle.is_empty() {
            vec![model.selected_layout]
        } else {
            model.layouts.active_cycle.clone()
        };
        Self {
            sample_windows: SAMPLE_WINDOWS_DEFAULT,
            places: used_places(model, localizer),
            confirmed: cycle.clone(),
            cycle,
            active: model.selected_layout,
            shown: model.selected_layout,
            per_workspace: model.per_workspace_layouts,
            active_workspace: model.active_workspace,
            focused_monitor: (!model
                .general
                .control_offered(super::edit::ControlId::PerWorkspaceLayouts.id()))
            .then(|| {
                model
                    .monitors
                    .iter()
                    .find(|(id, _)| Some(*id) == model.layout_output.or(model.focused_output))
                    .map(|(id, name)| {
                        monitor_label(
                            name,
                            model.monitor_connectors.get(id).and_then(Option::as_deref),
                        )
                    })
            })
            .flatten(),
            areas: model
                .workspace_layout_rows
                .iter()
                .map(|row| Area {
                    workspace: row.workspace,
                    name: workspace_display_name(localizer, row.workspace, Some(&row.name)),
                    layout: row.layout,
                })
                .collect(),
        }
    }

    /// Reads the layout in use and the areas again from `model`. The cycle is the session's
    /// when it changed since the page last read it (a reload of the configuration); while the
    /// session still holds the cycle the page last read, the page keeps its own, which is the
    /// edit the session has not applied yet. The card shown stays, or the layout in use (else
    /// the first card) takes its place when the new cycle has no card for it.
    pub fn follow(&mut self, model: &PreferencesModel, localizer: &Localizer) {
        let fresh = Self::new(model, localizer);
        self.active = fresh.active;
        self.per_workspace = fresh.per_workspace;
        self.active_workspace = fresh.active_workspace;
        self.areas = fresh.areas;
        self.focused_monitor = fresh.focused_monitor;
        self.places = fresh.places;
        if fresh.confirmed != self.confirmed {
            self.cycle = fresh.cycle;
            self.confirmed = fresh.confirmed;
            if self.shown_position().is_none() {
                self.shown = if self.cycle.contains(&self.active) {
                    self.active
                } else {
                    self.cycle[0]
                };
            }
        }
    }

    pub fn cycle(&self) -> &[LayoutId] {
        &self.cycle
    }

    pub fn active(&self) -> LayoutId {
        self.active
    }

    /// Records the layout `workspace` now uses, for the badge.
    pub fn set_area_layout(&mut self, workspace: u32, layout: LayoutId) {
        for area in self.areas.iter_mut().filter(|a| a.workspace == workspace) {
            area.layout = layout;
        }
    }

    /// Records whether workspaces keep their own layout, for the badge.
    pub fn set_per_workspace(&mut self, per_workspace: bool) {
        self.per_workspace = per_workspace;
    }

    pub fn shown(&self) -> LayoutId {
        self.shown
    }

    /// The position of the card shown, or `None` when the layout in the preview left the cycle.
    pub fn shown_position(&self) -> Option<usize> {
        self.cycle.iter().position(|id| *id == self.shown)
    }

    /// Selecting a card changes only the preview.
    pub fn show(&mut self, position: usize) {
        if let Some(id) = self.cycle.get(position) {
            self.shown = *id;
        }
    }

    /// Whether the layout in the preview is the one in use.
    pub fn shown_is_active(&self) -> bool {
        self.shown == self.active
    }

    /// The title of the preview, using `ui-layouts-preview-of`.
    pub fn preview_title(&self, localizer: &Localizer) -> String {
        localizer.text_with_pairs(
            "ui-layouts-preview-of",
            &[("name", layout_label(self.shown, localizer))],
        )
    }

    /// The pill next to the preview uses `ui-layouts-in-use` or `ui-layouts-in-use-in` and
    /// [`Self::badge`] resolves it. When workspaces have separate layouts, only the current
    /// area counts.
    pub fn badge_text(&self) -> Option<TextRef> {
        if self.shown_is_active()
            && let Some(name) = &self.focused_monitor
        {
            return Some(
                TextRef::new(tessera_i18n::ids::UI_LAYOUTS_IN_USE_IN)
                    .arg("areas", TextArg::Data(name.clone())),
            );
        }
        let here = self.per_workspace.then(|| {
            self.areas
                .iter()
                .find(|area| area.workspace == self.active_workspace && area.layout == self.shown)
        });
        if let Some(area) = here.flatten() {
            return Some(
                TextRef::new(tessera_i18n::ids::UI_LAYOUTS_IN_USE_IN)
                    .arg("areas", TextArg::Data(area.name.clone())),
            );
        }
        self.shown_is_active()
            .then(|| TextRef::new(tessera_i18n::ids::UI_LAYOUTS_IN_USE))
    }

    /// The line under the layout name uses `ui-layouts-in-use-in` and lists every place where
    /// the layout is used; `None` when no place uses it.
    pub fn in_use_places_text(places: &[&str]) -> Option<TextRef> {
        (!places.is_empty()).then(|| {
            TextRef::new(tessera_i18n::ids::UI_LAYOUTS_IN_USE_IN)
                .arg("areas", TextArg::Data(places.join(", ")))
        })
    }

    /// What the line under the name of `layout` says when it is in use; `None` when it is
    /// unused.
    pub fn in_use_text(&self, layout: LayoutId) -> Option<TextRef> {
        let places: Vec<&str> = self
            .places
            .iter()
            .filter(|(used, _)| *used == layout)
            .map(|(_, place)| place.as_str())
            .collect();
        Self::in_use_places_text(&places)
    }

    /// The pill next to the preview ([`Self::badge_text`]) in the language of `localizer`.
    pub fn badge(&self, localizer: &Localizer) -> Option<String> {
        self.badge_text().map(|text| text.resolve(localizer))
    }

    /// How many sample windows the preview draws.
    pub const fn sample_windows(&self) -> u32 {
        self.sample_windows
    }

    /// Sets the sample windows of the preview; a count the stepper does not offer is not taken.
    pub fn set_sample_windows(&mut self, count: u32) {
        if (SAMPLE_WINDOWS_MIN..=SAMPLE_WINDOWS_MAX).contains(&count) {
            self.sample_windows = count;
        }
    }

    /// Asks to make the layout in the preview the layout in use, without touching the cycle;
    /// `Err` when there is nothing to ask.
    pub fn use_shown(&self) -> Result<CycleAsk, CycleEdit> {
        if self.shown == self.active {
            return Err(CycleEdit::default());
        }
        Ok(CycleAsk {
            change: PreferencesChange::SelectLayout(self.shown),
            next: Next::Active {
                id: self.shown,
                shown: None,
            },
            select: None,
            fallback: None,
        })
    }

    /// Asks to make `id` the layout in use and the one in the preview (the default-layout
    /// choice).
    #[must_use]
    pub fn choose(&self, id: LayoutId) -> CycleAsk {
        CycleAsk {
            change: PreferencesChange::SelectLayout(id),
            next: Next::Active {
                id,
                shown: Some(id),
            },
            select: None,
            fallback: None,
        }
    }

    /// Asks to move the card at `position` to `target` in one saved change; a card dropped
    /// where it stands asks for nothing.
    pub fn move_to(&self, position: usize, target: usize) -> Result<CycleAsk, CycleEdit> {
        if position >= self.cycle.len() || target >= self.cycle.len() {
            return Err(CycleEdit::default());
        }
        if position == target {
            return Err(CycleEdit {
                select: Some(position),
                error: None,
            });
        }
        let mut moved = self.cycle.clone();
        let id = moved.remove(position);
        moved.insert(target, id);
        Ok(Self::commit(moved, Some(target), Some(position)))
    }

    /// Asks to take the card at `position` out of the cycle; the last card stays.
    pub fn remove_at(&self, position: usize) -> Result<CycleAsk, CycleEdit> {
        let Some(id) = self.cycle.get(position).copied() else {
            return Err(CycleEdit::default());
        };
        let Some(without) = cycle_toggled(&self.cycle, id) else {
            return Err(CycleEdit {
                select: Some(position),
                error: None,
            });
        };
        let select = position.min(without.len() - 1);
        Ok(Self::commit(without, Some(select), Some(position)))
    }

    /// Asks to append `id` to the cycle unless it is there.
    pub fn add(&self, id: LayoutId) -> Result<CycleAsk, CycleEdit> {
        if self.cycle.contains(&id) {
            return Err(CycleEdit::default());
        }
        let Some(with) = cycle_toggled(&self.cycle, id) else {
            return Err(CycleEdit::default());
        };
        let last = with.len() - 1;
        Ok(Self::commit(with, Some(last), self.shown_position()))
    }

    /// The session took the edit `ask` stands for: the cycle (or the layout in use) is what it
    /// asked for.
    pub fn accept(&mut self, ask: &CycleAsk) -> CycleEdit {
        match &ask.next {
            Next::Cycle(cycle) => {
                self.cycle.clone_from(cycle);
                if let Some(id) = ask.select.and_then(|position| self.cycle.get(position)) {
                    self.shown = *id;
                }
            }
            Next::Active { id, shown } => {
                self.active = *id;
                if let Some(shown) = shown {
                    self.shown = *shown;
                }
            }
        }
        CycleEdit {
            select: ask.select,
            error: None,
        }
    }

    /// Saves `cycle`; a refusal keeps the old cycle and selects `fallback`.
    fn commit(cycle: Vec<LayoutId>, select: Option<usize>, fallback: Option<usize>) -> CycleAsk {
        CycleAsk {
            change: PreferencesChange::SetLayoutCycle(cycle.clone()),
            next: Next::Cycle(cycle),
            select,
            fallback,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> (CycleState, Localizer) {
        let localizer = Localizer::with_locale("en");
        let model = PreferencesModel::new(&localizer);
        (CycleState::new(&model, &localizer), localizer)
    }

    #[test]
    fn the_badge_names_the_active_area_when_it_uses_the_shown_layout() {
        let (mut state, localizer) = state();
        assert_eq!(
            state.badge(&localizer),
            Some(localizer.text("ui-layouts-in-use"))
        );
        state.set_per_workspace(true);
        state.areas = vec![
            Area {
                workspace: 1,
                name: "Other".to_owned(),
                layout: state.shown,
            },
            Area {
                workspace: 0,
                name: "Desk".to_owned(),
                layout: state.shown,
            },
        ];
        let badge = state.badge(&localizer).unwrap();
        assert!(
            badge.contains("Desk") && !badge.contains("Other"),
            "{badge}"
        );
        state.areas.clear();
        let elsewhere = state
            .cycle()
            .iter()
            .position(|id| *id != state.active())
            .unwrap();
        state.show(elsewhere);
        assert_eq!(state.badge(&localizer), None);
    }

    #[test]
    fn the_badge_names_the_focused_monitor_with_its_connector() {
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        super::super::preview_monitors(&mut model);
        // Workspaces cannot keep their own layout, so the badge names the focused monitor.
        model.general.unavailable.insert(
            super::super::edit::ControlId::PerWorkspaceLayouts
                .id()
                .to_owned(),
            String::new(),
        );
        let badge = CycleState::new(&model, &localizer).badge(&localizer);
        assert!(
            badge
                .as_deref()
                .is_some_and(|b| b.contains("Primary (DP-2)")),
            "{badge:?}"
        );
    }
}

#[cfg(test)]
mod move_tests {
    use rstest::rstest;

    use super::*;

    fn state() -> CycleState {
        let localizer = Localizer::with_locale("en");
        CycleState::new(&PreferencesModel::new(&localizer), &localizer)
    }

    #[rstest]
    #[case::down(0, 2)]
    #[case::up(2, 0)]
    #[case::to_the_end(0, usize::MAX)]
    #[case::to_the_start(usize::MAX, 0)]
    fn a_move_asks_for_one_cycle_with_the_layout_at_its_new_place(
        #[case] from: usize,
        #[case] to: usize,
    ) {
        let state = state();
        let last = state.cycle().len() - 1;
        let (from, to) = (from.min(last), to.min(last));
        let mut expected = state.cycle().to_vec();
        let moved = expected.remove(from);
        expected.insert(to, moved);
        let ask = state.move_to(from, to).unwrap();
        assert_eq!(ask.change, PreferencesChange::SetLayoutCycle(expected));
        assert_eq!((ask.select, ask.fallback), (Some(to), Some(from)));
    }

    #[rstest]
    #[case::same_place(1, 1)]
    #[case::from_out_of_range(usize::MAX, 0)]
    #[case::to_out_of_range(0, usize::MAX)]
    fn a_move_that_changes_nothing_asks_for_nothing(#[case] from: usize, #[case] to: usize) {
        let edit = state().move_to(from, to).unwrap_err();
        assert_eq!(edit.error, None);
    }
}

#[cfg(test)]
mod area_tests {
    use super::*;

    #[test]
    fn choosing_a_layout_changes_active_and_shown_only_once_accepted() {
        let localizer = Localizer::with_locale("en");
        let model = PreferencesModel::new(&localizer);
        let mut state = CycleState::new(&model, &localizer);
        let (active, shown) = (state.active(), state.shown());
        let other = LayoutId::DEFAULT_CYCLE
            .iter()
            .copied()
            .find(|id| *id != active)
            .unwrap();
        let ask = state.choose(other);
        let refusal = ChangeFailure::Rejected("no".to_owned());
        assert_eq!(ask.refused(&refusal).error.as_deref(), Some("no"));
        assert_eq!((state.active(), state.shown()), (active, shown));
        state.accept(&ask);
        assert_eq!((state.active(), state.shown()), (other, other));
    }

    #[test]
    fn an_area_layout_follows_its_workspace() {
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.per_workspace_layouts = true;
        model.workspace_layout_rows = vec![super::super::WorkspaceLayoutRow {
            workspace: 3,
            name: "Desk".to_owned(),
            layout: LayoutId::Tall,
        }];
        model.active_workspace = 3;
        let mut state = CycleState::new(&model, &localizer);
        state.show(0);
        let shown = state.shown();
        state.set_area_layout(3, shown);
        assert!(state.badge(&localizer).unwrap().contains("Desk"));
        state.set_per_workspace(false);
        assert_eq!(
            state.badge(&localizer),
            state
                .shown_is_active()
                .then(|| localizer.text("ui-layouts-in-use"))
        );
    }
}

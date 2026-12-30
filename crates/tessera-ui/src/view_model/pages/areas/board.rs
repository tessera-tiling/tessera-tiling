// SPDX-License-Identifier: GPL-3.0-or-later
use crate::preferences::{
    AreaCard, AreaInitials, AreaMoveOutcome, AreaWindow, AreasState, MoveStep,
};
use std::collections::BTreeMap;

use super::rows::NO_INITIAL;
use crate::preferences::{ArrangementChoice, PlacementState, PreferencesModel};

impl AreasState {
    /// The board: one card per area, or per monitor in monitor mode, in
    /// order, with its layout and window counts.
    pub fn cards(&self, model: &PreferencesModel) -> Vec<AreaCard> {
        self.cards_on(model, None)
    }

    /// [`Self::cards`] counting, with areas as destinations, only the windows
    /// on monitor `output`; `None` counts them all. Monitor cards ignore it:
    /// each already is one monitor. The layout of an area is the one in force on that monitor,
    /// else on the monitor in use.
    pub fn cards_on(&self, model: &PreferencesModel, output: Option<u32>) -> Vec<AreaCard> {
        let monitors = self.moves_to_monitors();
        let own_layouts = model.arrangement == ArrangementChoice::IndependentPerOutput;
        let monitor = output.or(model.focused_output).and_then(|shown| {
            let mut known = model.monitors.iter();
            known.find(|(id, _)| *id == shown).map(|(_, name)| name)
        });
        self.board()
            .iter()
            .map(|(id, name)| {
                let here_windows = self.windows.iter().filter(|w| self.on_card(w, *id, output));
                let (floating, tiled) =
                    here_windows.fold((0, 0), |(floating, tiled), window| match window.state {
                        PlacementState::Tiled => (floating, tiled + 1),
                        PlacementState::Floating => (floating + 1, tiled),
                        PlacementState::FullScreen => (floating, tiled),
                    });
                let layout = if monitors {
                    // A monitor card shows the layout of the area in force on it.
                    model
                        .workspace_output_layouts
                        .iter()
                        .find(|(workspace, output, _)| {
                            *workspace == model.active_workspace && output == name
                        })
                        .map_or(model.selected_layout, |(_, _, layout)| *layout)
                } else {
                    let base = model
                        .workspace_layout_rows
                        .iter()
                        .find(|row| model.per_workspace_layouts && row.workspace == *id)
                        .map_or(model.selected_layout, |row| row.layout);
                    // The entries of a monitor for another area wait while all share one layout.
                    model
                        .workspace_output_layouts
                        .iter()
                        .filter(|_| own_layouts || *id == model.active_workspace)
                        .find(|(workspace, name, _)| workspace == id && Some(name) == monitor)
                        .map_or(base, |(_, _, layout)| *layout)
                };
                AreaCard {
                    area: *id,
                    name: name.clone(),
                    here: if monitors {
                        model.focused_output == Some(*id)
                    } else {
                        *id == model.active_workspace
                    },
                    layout,
                    tiled,
                    floating,
                }
            })
            .collect()
    }

    /// The letters the thumbnail of the card `id` draws: the letter of each
    /// window that takes part in the layout and of each floating window, in
    /// the order the card lists them.
    ///
    /// `output` narrows the windows to one monitor, as [`Self::cards_on`]
    /// does for the counts; a monitor card ignores it.
    pub fn card_initials(&self, id: u32, output: Option<u32>) -> AreaInitials {
        let mut initials = AreaInitials::default();
        for window in self.windows.iter().filter(|w| self.on_card(w, id, output)) {
            let letter = self
                .initials
                .get(&window.window)
                .map_or(NO_INITIAL, String::as_str)
                .to_owned();
            let initial = super::model::AreaInitial {
                window: Some(window.window),
                letter,
            };
            match window.state {
                PlacementState::Tiled => initials.tiled.push(initial),
                PlacementState::Floating => initials.floating.push(initial),
                // A full-screen window is in a Space of its own, not on the card's desktop.
                PlacementState::FullScreen => {}
            }
        }
        initials
    }

    /// Whether `window` is one of the windows the card `id` counts and draws.
    pub(super) fn on_card(&self, window: &AreaWindow, id: u32, output: Option<u32>) -> bool {
        if self.moves_to_monitors() {
            window.output == Some(id)
        } else {
            window.area == id && output.is_none_or(|only| window.output == Some(only))
        }
    }

    /// Records the result of `plan`: `failed` names the windows the session
    /// did not move. The moved ones leave the selection and, when any moved,
    /// become the undo; the failed ones stay selected.
    pub fn record_move(
        &mut self,
        plan: &[MoveStep],
        failed: &[tessera_core::layout::WindowId],
    ) -> AreaMoveOutcome {
        let destination = plan.first().map_or(0, |step| step.to);
        let moved: Vec<MoveStep> = plan
            .iter()
            .filter(|step| !failed.contains(&step.window))
            .copied()
            .collect();
        for step in &moved {
            self.selected.remove(&step.window);
            if let Some(window) = self.windows.iter_mut().find(|w| w.window == step.window) {
                if self.monitors.is_empty() {
                    window.area = step.to;
                } else {
                    window.output = Some(step.to);
                }
            }
        }
        let outcome = AreaMoveOutcome {
            moved: moved.len(),
            failed: plan.len() - moved.len(),
            destination,
            app: if moved.len() == 1 {
                moved
                    .first()
                    .and_then(|step| self.windows.iter().find(|w| w.window == step.window))
                    .map(|window| window.app_name.clone())
            } else {
                None
            },
            reason: None,
        };
        // A window whose previous monitor the session did not say (`from` is `u32::MAX`) has
        // nowhere to be put back: it is left out of the undo.
        let undo: Vec<MoveStep> = moved
            .into_iter()
            .filter(|step| step.from != u32::MAX)
            .map(|step| MoveStep {
                window: step.window,
                from: step.to,
                to: step.from,
            })
            .collect();
        self.undo = (!undo.is_empty()).then_some(undo);
        outcome
    }

    /// Whether an undo is on offer.
    pub fn has_undo(&self) -> bool {
        self.undo.is_some()
    }

    /// Takes the undo: the moves that put the moved windows back. It is
    /// offered once.
    pub fn take_undo(&mut self) -> Option<Vec<MoveStep>> {
        self.undo.take()
    }

    /// Drops the undo (the reader did something else).
    pub fn forget_undo(&mut self) {
        self.undo = None;
    }

    /// The areas in display order: the named ones, then any other area a
    /// window reports, by index.
    pub(super) fn area_order(&self) -> Vec<u32> {
        let mut order: Vec<u32> = self.areas.iter().map(|(area, _)| *area).collect();
        let extra: BTreeMap<u32, ()> = self
            .windows
            .iter()
            .filter(|window| !order.contains(&window.area))
            .map(|window| (window.area, ()))
            .collect();
        order.extend(extra.into_keys());
        order
    }
}

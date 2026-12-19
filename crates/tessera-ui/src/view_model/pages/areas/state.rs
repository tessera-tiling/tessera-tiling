// SPDX-License-Identifier: GPL-3.0-or-later
use crate::preferences::{
    AreaCard, AreaFilter, AreaGroup, AreaWindow, BoardTexts, CardTexts, MoveStep,
    destination_unavailable, monitor_resolution_text,
};
use std::collections::{BTreeMap, BTreeSet};
use tessera_core::layout::WindowId;

use super::board_monitors;
use super::rows::{matches_query, windows_of};
use crate::preferences::{OpenWindowRow, PreferencesModel};

/// The state of the page, independent of any toolkit.
///
/// A plain state holder the providers draw.
#[derive(Clone, Debug)]
pub struct AreasState {
    pub(super) areas: Vec<(u32, String)>,
    pub(super) windows: Vec<AreaWindow>,
    /// The letter the thumbnail of a card draws for each window, by window id.
    pub(super) initials: BTreeMap<tessera_core::layout::WindowId, String>,
    pub(super) filter: AreaFilter,
    pub(super) query: String,
    pub(super) selected: BTreeSet<tessera_core::layout::WindowId>,
    pub(super) destination: Option<u32>,
    pub(super) context: Option<u32>,
    pub(super) undo: Option<Vec<MoveStep>>,
    /// Monitors (output id, name) when the destination is a monitor instead
    /// of an area; empty while the destination is an area.
    pub(super) monitors: Vec<(u32, String)>,
    /// The monitors a window can be sent to: every monitor but the card the
    /// list shows. Empty while the destination is an area.
    pub(super) monitor_targets: Vec<(u32, String)>,
    /// The monitors are cards to look at only: no window can be sent to one.
    pub(super) monitors_view_only: bool,
}

impl AreasState {
    /// The state for the named `areas` (index and display name, in order) and
    /// the windows `rows` reports; `active` is the area the session is on.
    ///
    /// A row without a placement is not listed: no area is known for it, so it
    /// cannot be moved.
    pub fn new(areas: Vec<(u32, String)>, rows: &[OpenWindowRow], active: u32) -> Self {
        let context = areas
            .iter()
            .map(|(area, _)| *area)
            .find(|area| *area == active)
            .or_else(|| areas.first().map(|(area, _)| *area));
        let (windows, initials) = windows_of(rows);
        Self {
            areas,
            windows,
            initials,
            filter: AreaFilter::All,
            query: String::new(),
            selected: BTreeSet::new(),
            destination: None,
            context,
            undo: None,
            monitors: Vec::new(),
            monitor_targets: Vec::new(),
            monitors_view_only: false,
        }
    }

    /// Makes the destination a monitor (output id and name) instead of an
    /// area, for a backend that cannot move a window to another area.
    pub fn use_monitors(&mut self, monitors: Vec<(u32, String)>) {
        self.set_monitors(monitors, false);
    }

    fn set_monitors(&mut self, monitors: Vec<(u32, String)>, view_only: bool) {
        self.monitors = monitors;
        self.monitors_view_only = view_only;
        self.destination = None;
        self.undo = None;
        self.refresh_monitor_targets();
    }

    /// Makes the cards the monitors `model` offers when areas cannot be moved between: to move
    /// windows between them when the adapter can ([`monitor_alternative`]), else to look at
    /// them (`PreferencesModel::monitors`). Leaves the cards as areas when areas work.
    pub fn use_monitors_of(&mut self, model: &PreferencesModel) {
        if let Some((monitors, view_only)) = board_monitors(model) {
            self.set_monitors(monitors.to_vec(), view_only);
        }
    }

    /// Whether the monitor cards only show: no window can be sent to a monitor.
    pub fn monitors_view_only(&self) -> bool {
        self.monitors_view_only
    }

    /// Whether the destination is a monitor.
    pub fn moves_to_monitors(&self) -> bool {
        !self.monitors.is_empty()
    }

    /// The cards the board shows: the areas, or the monitors in monitor mode.
    pub fn board(&self) -> &[(u32, String)] {
        if self.monitors.is_empty() {
            &self.areas
        } else {
            &self.monitors
        }
    }

    /// The destinations the pop-up lists: the areas, or the monitors but the
    /// card the list shows. With one monitor there is nowhere else to go.
    pub fn destinations(&self) -> &[(u32, String)] {
        if self.monitors.is_empty() {
            &self.areas
        } else {
            &self.monitor_targets
        }
    }

    /// The display name of destination `id`, or of the card the list shows.
    pub fn destination_name(&self, id: u32) -> Option<&str> {
        self.destinations()
            .iter()
            .chain(self.board().iter())
            .find(|(index, _)| *index == id)
            .map(|(_, name)| name.as_str())
    }

    /// The card the list shows in monitor mode: the one the filter names.
    pub(super) fn current_card(&self) -> Option<u32> {
        match self.filter {
            AreaFilter::Area(card) => Some(card),
            AreaFilter::All => None,
        }
    }

    /// Recomputes the monitors a window can be sent to: every monitor but the
    /// card the list shows. One monitor leaves nowhere to go.
    fn refresh_monitor_targets(&mut self) {
        self.monitor_targets = if self.monitors_view_only || self.monitors.len() < 2 {
            Vec::new()
        } else {
            let current = self.current_card();
            self.monitors
                .iter()
                .filter(|(id, _)| Some(*id) != current)
                .cloned()
                .collect()
        };
    }

    /// Reads the windows again, keeping the selection of those still open.
    pub fn refresh(&mut self, rows: &[OpenWindowRow]) {
        let (windows, initials) = windows_of(rows);
        self.windows = windows;
        self.initials = initials;
        let open: BTreeSet<WindowId> = self.windows.iter().map(|window| window.window).collect();
        self.selected.retain(|window| open.contains(window));
    }

    /// Every listed window.
    pub fn total(&self) -> usize {
        self.windows.len()
    }

    /// The chips of the filter with the count of windows behind each: the
    /// total first, then each area in order. Counts ignore the search.
    pub fn filter_counts(&self) -> Vec<(AreaFilter, usize)> {
        let mut counts = vec![(AreaFilter::All, self.windows.len())];
        if self.moves_to_monitors() {
            counts.extend(self.monitors.iter().map(|(monitor, _)| {
                let count = self
                    .windows
                    .iter()
                    .filter(|w| w.output == Some(*monitor))
                    .count();
                (AreaFilter::Area(*monitor), count)
            }));
            return counts;
        }
        counts.extend(self.area_order().into_iter().map(|area| {
            let count = self.windows.iter().filter(|w| w.area == area).count();
            (AreaFilter::Area(area), count)
        }));
        counts
    }

    pub fn filter(&self) -> AreaFilter {
        self.filter
    }

    /// Chooses what the list shows: every card, or one of them.
    pub fn set_filter(&mut self, filter: AreaFilter) {
        self.filter = filter;
        if self.moves_to_monitors() {
            self.refresh_monitor_targets();
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_owned();
    }

    /// The display name of `area`, `None` for an area the list does not name.
    pub fn area_name(&self, area: u32) -> Option<&str> {
        self.areas
            .iter()
            .find(|(index, _)| *index == area)
            .map(|(_, name)| name.as_str())
    }

    /// The name of `area`, or the catalog's numbered name for one the list does not name.
    pub fn area_label(&self, area: u32, localizer: &tessera_i18n::Localizer) -> String {
        self.area_name(area).map_or_else(
            || {
                tessera_i18n::workspace_name(
                    localizer,
                    u32::try_from(crate::preferences::labels::display_ordinal(area))
                        .unwrap_or(u32::MAX),
                )
            },
            str::to_owned,
        )
    }

    /// The name of destination `id` (a monitor or an area), numbered when none names it.
    pub fn destination_label(&self, id: u32, localizer: &tessera_i18n::Localizer) -> String {
        self.destination_name(id)
            .map_or_else(|| self.area_label(id, localizer), str::to_owned)
    }

    /// The named areas, in order.
    pub fn areas(&self) -> &[(u32, String)] {
        &self.areas
    }

    /// The groups the page lists: the cards the filter lets through, each with
    /// the windows that pass the search. In monitor mode a card is a monitor
    /// and its windows are the ones on it.
    pub fn groups(&self) -> Vec<AreaGroup> {
        let needle = self.query.trim().to_lowercase();
        if self.moves_to_monitors() {
            return self
                .monitors
                .iter()
                .filter(|(monitor, _)| match self.filter {
                    AreaFilter::All => true,
                    AreaFilter::Area(only) => only == *monitor,
                })
                .map(|(monitor, name)| AreaGroup {
                    area: *monitor,
                    name: name.clone(),
                    windows: self
                        .windows
                        .iter()
                        .filter(|window| {
                            window.output == Some(*monitor) && matches_query(window, &needle)
                        })
                        .cloned()
                        .collect(),
                })
                .collect();
        }
        self.area_order()
            .into_iter()
            .filter(|area| match self.filter {
                AreaFilter::All => true,
                AreaFilter::Area(only) => only == *area,
            })
            .map(|area| AreaGroup {
                area,
                name: self.area_name(area).map_or_else(
                    || crate::preferences::labels::display_ordinal(area).to_string(),
                    str::to_owned,
                ),
                windows: self
                    .windows
                    .iter()
                    .filter(|window| window.area == area && matches_query(window, &needle))
                    .cloned()
                    .collect(),
            })
            .collect()
    }

    /// How many windows the groups list now.
    pub fn visible_count(&self) -> usize {
        self.groups().iter().map(|group| group.windows.len()).sum()
    }

    pub fn is_selected(&self, window: WindowId) -> bool {
        self.selected.contains(&window)
    }

    pub fn selected_count(&self) -> usize {
        self.selected.len()
    }

    /// The selected windows, in inspection order, whatever the filter and
    /// the search show.
    pub fn selected_windows(&self) -> Vec<&AreaWindow> {
        self.windows
            .iter()
            .filter(|window| self.selected.contains(&window.window))
            .collect()
    }

    /// Selects `window`, or drops it from the selection when it was selected.
    /// An id the list does not hold is ignored.
    pub fn toggle(&mut self, window: WindowId) {
        if self.selected.remove(&window) {
            return;
        }
        if self.windows.iter().any(|listed| listed.window == window) {
            self.selected.insert(window);
        }
    }

    /// Drops every window from the selection.
    pub fn clear_selection(&mut self) {
        self.selected.clear();
    }

    pub fn destination(&self) -> Option<u32> {
        self.destination
    }

    pub fn set_destination(&mut self, destination: Option<u32>) {
        self.destination = destination;
    }

    /// The area the strip's "Area" and "Layout in use" controls show.
    pub fn context_area(&self) -> Option<u32> {
        self.context
    }

    pub fn set_context_area(&mut self, area: u32) {
        if self.areas.iter().any(|(index, _)| *index == area) {
            self.context = Some(area);
        }
    }

    /// Whether the Move button has something to do: a destination and at
    /// least one selected window that is not already there.
    pub fn can_move(&self) -> bool {
        !self.plan_move().is_empty()
    }

    /// Whether the page offers to move windows: there is another card to go to, and the session
    /// can send them there (to an area, or to a monitor when areas cannot be moved between).
    pub fn offers_moves(&self, model: &PreferencesModel) -> bool {
        (self.moves_to_monitors() && !self.monitors_view_only()
            || destination_unavailable(model).is_none())
            && self.board().len() > 1
    }

    /// What the "Move to…" menu of a row offers: every destination but where the window is,
    /// and none while the page offers no move.
    pub fn row_destinations(
        &self,
        model: &PreferencesModel,
        window: &AreaWindow,
    ) -> Vec<(u32, String)> {
        if !self.offers_moves(model) {
            return Vec::new();
        }
        let here = if self.moves_to_monitors() {
            window.output
        } else {
            Some(window.area)
        };
        self.destinations()
            .iter()
            .filter(|(id, _)| Some(*id) != here)
            .cloned()
            .collect()
    }

    /// Whether the bar of the selection shows: only while a window is selected.
    pub fn has_selection(&self) -> bool {
        self.selected_count() > 0
    }

    /// The windows of the card `shown` that pass the search: its area, or its monitor when the
    /// cards are monitors.
    pub fn windows_on_card(&self, shown: u32) -> Vec<AreaWindow> {
        self.groups()
            .into_iter()
            .flat_map(|group| group.windows)
            .filter(|window| self.on_card(window, shown, None))
            .collect()
    }

    /// Every text the board draws for `cards` (what [`AreasState::cards`] answers): the
    /// sentence for no card at all, or the texts of each card. A missing destination is not
    /// among them; only diagnostics says why.
    pub fn board_texts(
        &self,
        cards: &[AreaCard],
        model: &PreferencesModel,
        localizer: &tessera_i18n::Localizer,
    ) -> BoardTexts {
        let monitors = self.moves_to_monitors();
        BoardTexts {
            empty: cards.is_empty().then(|| localizer.text("ui-areas-no-area")),
            cards: cards
                .iter()
                .map(|card| CardTexts {
                    label: card.label(localizer),
                    name: card.name.clone(),
                    here: card.here_text(localizer),
                    lines: vec![
                        monitors
                            .then(|| monitor_resolution_text(model, card.area, localizer))
                            .flatten()
                            .into_iter()
                            .chain(Some(card.counts(localizer)))
                            .chain((card.floating > 0).then(|| card.floating_text(localizer)))
                            .collect::<Vec<_>>()
                            .join(" · "),
                    ],
                })
                .collect(),
        }
    }
}

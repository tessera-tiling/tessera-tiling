// SPDX-License-Identifier: GPL-3.0-or-later
use super::text;
use crate::preferences::layout_label;
use crate::preferences::{OpenWindowRow, PlacementState, PreferencesModel};
use tessera_core::layout::WindowId;

/// Which windows the list shows, by area.
///
/// A closed set of choices the filter chips offer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AreaFilter {
    /// Every area.
    All,
    /// One area, by its 0-based index; in monitor mode, one monitor, by its
    /// output id.
    Area(u32),
}

/// One window of the list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AreaWindow {
    /// The window's id in the window system.
    pub window: WindowId,
    /// The application id.
    pub app: String,
    /// The readable application name the system gives, or the id when it gives none.
    pub app_name: String,
    /// The title, `None` when untitled or redacted.
    pub title: Option<String>,
    /// The area the window is in now.
    pub area: u32,
    /// Whether the window takes part in the layout, floats or is full screen.
    pub state: PlacementState,
    /// Whether the window occupies a main-pane slot in the layout.
    pub main_pane: bool,
    /// Whether the window is sticky across workspaces.
    pub sticky: bool,
    /// Whether the window is in the scratchpad.
    pub scratchpad: bool,
    /// Whether the window is zoomed.
    pub zoomed: bool,
    /// The output the window is on, `None` when the session does not say.
    pub output: Option<u32>,
}

/// The windows of one area, as the page lists them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AreaGroup {
    /// The area's 0-based index.
    pub area: u32,
    /// The area's display name.
    pub name: String,
    /// The windows that pass the search, in inspection order.
    pub windows: Vec<AreaWindow>,
}

/// One area (or monitor) of the board.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AreaCard {
    /// The area's 0-based index, or the monitor's output id in monitor mode.
    pub area: u32,
    /// The display name.
    pub name: String,
    /// Whether the session is on this area now.
    pub here: bool,
    /// The layout the area uses.
    pub layout: tessera_core::layout::LayoutId,
    /// Windows that take part in the layout.
    pub tiled: usize,
    /// Windows that float.
    pub floating: usize,
}

impl AreaCard {
    /// The accessible name of the card: name, window counts and layout.
    pub fn label(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text_with_pairs(
            "ui-areas-card-label",
            &[
                ("name", self.name.clone()),
                ("tiled", self.tiled.to_string()),
                ("floating", self.floating.to_string()),
                ("layout", layout_label(self.layout, localizer)),
            ],
        )
    }

    /// The windows of the card that take part in the layout, and the layout
    /// they follow.
    pub fn tiled_text(&self, localizer: &tessera_i18n::Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("count", self.tiled);
        args.set("layout", layout_label(self.layout, localizer));
        localizer.text_with(text::CARD_TILED.as_str(), &args)
    }

    /// The windows of the card that float.
    pub fn floating_text(&self, localizer: &tessera_i18n::Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("count", self.floating);
        localizer.text_with(text::CARD_FLOATING.as_str(), &args)
    }
}

/// The letters the thumbnail of a card draws: one for each window that takes
/// part in the layout and one for each floating window, in the order the
/// card lists them.
///
/// The letter comes from the name the user knows the application by (the
/// session's own name, when it gives one), never from the title of the
/// window.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AreaInitials {
    /// The letter of each window that takes part in the layout.
    pub tiled: Vec<String>,
    /// The letter of each floating window.
    pub floating: Vec<String>,
}

/// The size of the monitor `id`, its whole frame.
pub fn monitor_resolution(model: &PreferencesModel, id: u32) -> Option<(u32, u32)> {
    model.monitor_sizes.get(&id).copied()
}

/// The resolution the card of the monitor `id` shows: "{ $width } × { $height }".
pub fn monitor_resolution_text(
    model: &PreferencesModel,
    id: u32,
    localizer: &tessera_i18n::Localizer,
) -> Option<String> {
    let (width, height) = monitor_resolution(model, id)?;
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("width", width);
    args.set("height", height);
    Some(localizer.text_with(text::CARD_RESOLUTION.as_str(), &args))
}

/// The texts of one card of the board.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CardTexts {
    /// The accessible name of the card.
    pub label: String,
    /// The name beside the radio button.
    pub name: String,
    /// The mark of the area the user is on, when it is this one.
    pub here: Option<String>,
    /// The lines under the name: the resolution of the monitor when known, the arranged
    /// windows, and the floating ones when there are any.
    pub lines: Vec<String>,
}

/// Every text the board draws: the sentence for no card at all, or the texts of each card.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoardTexts {
    /// The sentence for a board without cards.
    pub empty: Option<String>,
    /// The texts of each card, in the order of the cards.
    pub cards: Vec<CardTexts>,
}

/// The application names of the windows on one card, for its thumbnail.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CardApps {
    /// The names of the windows that take part in the layout.
    pub tiled: Vec<String>,
    /// The names of the floating windows.
    pub floating: Vec<String>,
}

/// The application names of the windows on card `area` of `rows`: the arranged ones, then the
/// floating. A window the session gives no name is named by `fallback_name` of its identifier.
pub fn card_apps(
    rows: &[OpenWindowRow],
    area: u32,
    monitors: bool,
    fallback_name: impl Fn(&str) -> String,
) -> CardApps {
    let mut apps = CardApps::default();
    for row in rows {
        let Some(place) = &row.placement else {
            continue;
        };
        let here = if monitors {
            place.output == Some(area)
        } else {
            place.area == area
        };
        if here {
            let name = row
                .app_name
                .clone()
                .unwrap_or_else(|| fallback_name(&row.app));
            match place.state {
                PlacementState::Tiled => apps.tiled.push(name),
                PlacementState::Floating => apps.floating.push(name),
                PlacementState::FullScreen => {}
            }
        }
    }
    apps
}

/// The card the list shows first: the one the session is on, else the first.
pub fn initial_card(cards: &[AreaCard]) -> Option<u32> {
    cards
        .iter()
        .find(|card| card.here)
        .or_else(|| cards.first())
        .map(|card| card.area)
}

/// What the layout pop-up of a card offers: the layouts of the cycle, and the one in use when
/// the cycle lacks it.
pub fn layout_options(
    cycle: &[tessera_core::layout::LayoutId],
    current: tessera_core::layout::LayoutId,
) -> Vec<tessera_core::layout::LayoutId> {
    let mut options = cycle.to_vec();
    if !options.contains(&current) {
        options.push(current);
    }
    options
}

/// How many empty cells close the row of `row` cards: none when the board is one row, so that
/// one or two cards share the whole width (`auto-fit`).
pub fn filler_cells(cards: usize, row: usize, columns: usize) -> usize {
    if cards > columns { columns - row } else { 0 }
}

/// One window to move.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MoveStep {
    pub window: WindowId,
    pub from: u32,
    pub to: u32,
}

/// What a move did, for the page's report line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AreaMoveOutcome {
    /// Windows the session moved.
    pub moved: usize,
    /// Windows the session refused or could not move; they stay selected.
    pub failed: usize,
    /// The area the windows were sent to.
    pub destination: u32,
    /// The application of the window that moved, when exactly one moved.
    pub app: Option<String>,
    /// Why the session did not move the first window that failed, in the language of the user.
    pub reason: Option<String>,
}

impl AreaMoveOutcome {
    /// Catalog id of the report line; takes `{ $moved }`, `{ $failed }`, `{ $area }`.
    pub fn message_id(&self) -> tessera_i18n::Message {
        match (self.moved, self.failed) {
            (_, 0) => tessera_i18n::ids::UI_AREAS_MOVED,
            (0, _) => tessera_i18n::ids::UI_AREAS_MOVE_FAILED,
            _ => tessera_i18n::ids::UI_AREAS_MOVED_PARTIAL,
        }
    }
}

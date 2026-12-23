// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Areas and windows" page of the Preferences window: the board with one card
//! per area (or monitor), the filter, the windows of the card shown, the bar of the selection
//! and the notice of the last move with its undo.
//!
//! Everything comes from [`AreasState`] and [`PreferencesModel`]; this builder keeps nothing.
//! The drag of a window is the peer's: the tree declares the [`NodeKind::AreaBoard`] only. Every
//! text is a catalog id; a name the user gave (an area, a monitor, an application) travels as
//! data in the sentence that carries it.

use std::num::NonZeroU8;

use tessera_core::geometry::Insets;
use tessera_core::layout::LayoutOptions;

use crate::preview::{
    CellKind, ThumbnailCell, main_pane_ratio_fraction, thumbnail_cells_with, thumbnail_hidden_with,
};
use crate::toolkit::app_glyph::AppGlyph;
use crate::toolkit::component::{
    ChoiceOption, HeadingLevel, Level, Look, Miniature, MiniaturePiece, MonitorRect,
    MonitorScopeSpec, MonitorTopology, MonitorTopologySelector, NodeKind, NodeState, PreviewFrame,
    Symbol, TagTone, TextArg, TextRef, TreeNode,
};
use crate::toolkit::design_values::DesignValues;
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{
    Align, Axis, Compact, Hang, LayoutSpec, SharedExtent, Size, SizeRule, Span, Viewport, Weight,
    WindowSpec,
};
use crate::toolkit::names::{Measure, Spacing};

use super::super::edit::{ControlId, Edit};
use super::super::labels::display_ordinal;
use super::super::navigation::SectionId;
use super::super::text as areas_text;
use super::super::{
    AreaCard, AreaFilter, AreaMoveOutcome, AreaWindow, AreasState, OpenWindows, PreferencesModel,
    destination_unavailable, initial_card, layout_entry, layout_message, layout_options,
    monitor_resolution,
};
use super::{cards, notices};

mod area_cards;
mod board;
mod monitors;
mod moves;
mod windows;
use area_cards::*;
pub use board::*;
pub use monitors::*;
pub use moves::*;
use windows::*;

/// The id of the page under `content`; every node of the page hangs from it.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SectionId::Session.id())
}

/// What a window row carries while it is dragged onto an area card.
const DRAGGED_WINDOW: &str = "tessera-window:";

/// The text a peer hands the drag of the window row `row`; `None` for a node that is no row of
/// a window.
pub fn dragged_window(row: &NodeId) -> Option<String> {
    Some(format!("{DRAGGED_WINDOW}{}", row.key("row")?))
}

/// The edit a window dropped on the area card `card` makes: the choice of that area in the
/// pop-up of the window's row among `pop_ups`, the same event "Move to..." sends, so the page
/// plans and undoes it alike. `None` for a drop that is not a window, a card that is not an
/// area, or an area the pop-up does not offer (the window is there already).
pub fn drop_edit<'a>(
    dragged: &str,
    card: &NodeId,
    pop_ups: impl IntoIterator<Item = &'a TreeNode>,
) -> Option<(NodeId, Edit)> {
    let window = dragged.strip_prefix(DRAGGED_WINDOW)?;
    let area = card.key("card")?;
    let pop_up = pop_ups
        .into_iter()
        .find(|node| node.kind == NodeKind::Choice && node.id.key("row") == Some(window))?;
    let index = pop_up
        .options
        .iter()
        .position(|option| option.key == area)?;
    Some((pop_up.id.clone(), Edit::Choice(index)))
}

/// Why the window list is empty when the session cannot give it: the catalog sentence of an
/// [`OpenWindows`] that listed nothing, `None` when it listed (the list may be empty).
pub fn unavailable(windows: &OpenWindows) -> Option<TextRef> {
    match windows {
        OpenWindows::Listed(_) => None,
        OpenWindows::Unsupported => Some(TextRef::new(tessera_i18n::ids::UI_AREAS_UNSUPPORTED)),
        OpenWindows::Failed(detail) => Some(
            TextRef::new(tessera_i18n::ids::UI_WINDOW_PICKER_FAILED)
                .arg("detail", TextArg::Data(detail.clone())),
        ),
    }
}

/// The page, a group under `content`: the monitor `tabs` when they narrow anything, the
/// board, the heading with its search, the windows of the card shown (or
/// `unavailable`, the reason the session lists none), the bar of the selection, the
/// toast of `moved`, the last move, and the switches of what a move does beside moving.
pub fn page(
    content: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    tabs: &MonitorTabs,
    unavailable: Option<TextRef>,
    moved: Option<&AreaMoveOutcome>,
) -> TreeNode {
    bound_page(
        content,
        state,
        model,
        tabs,
        unavailable,
        moved,
        &mut Bindings::default(),
    )
}

use tessera_core::layout::WindowId;
#[derive(Clone, Copy)]
pub(super) enum Message {
    Search,
    Clear,
    Undo,
    Move,
    Follow(ControlId),
    CycleMonitor,
    Monitor(u32),
    Show(u32),
    Layout(u32),
    Select(WindowId),
    MoveOne(WindowId),
    Rule(WindowId),
    Integration(crate::IntegrationAction),
    CloseIntegration,
}

pub(super) type Bindings = super::state::Bindings<Message>;

pub(super) fn bound_page(
    content: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    tabs: &MonitorTabs,
    unavailable: Option<TextRef>,
    moved: Option<&AreaMoveOutcome>,
    bindings: &mut Bindings,
) -> TreeNode {
    let page = page_id(content);
    let tab = tabs.tab();
    let cards = state.cards_on(model, tab);
    let shown = shown_card(state, &cards);
    let windows = listed(state, shown, tab);
    let scope = tabs
        .shown()
        .then(|| topology_model(tabs, model).active_scope())
        .flatten();
    let page = TreeNode::new(page.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: None,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(model.debug.integration.as_ref().and_then(|handle| {
            super::integration::offer(
                &page,
                handle.status(),
                model.debug.window_manager_reachable(),
            )
        }))
        .with_children(monitor_selector(bindings, &page, tabs, model))
        // The prototype has no empty board: with no area to show nothing stands in its place.
        .with_children(
            (!cards.is_empty()).then(|| board(bindings, &page, state, model, &cards, shown, tabs)),
        )
        .with_child(head(bindings, &page, state, shown, scope.as_ref()))
        .with_child(body(bindings, &page, state, model, &windows, unavailable))
        .with_children(selection_bar(bindings, &page, state, model, &windows))
        .with_children(moved.map(|outcome| moved_toast(bindings, &page, state, outcome)))
        .with_children(on_move(bindings, &page, model))
        .with_child(monitor_return(bindings, &page, model));
    super::shell::headed(page, SectionId::Session, model, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card() -> AreaCard {
        AreaCard {
            area: 0,
            name: "Main".into(),
            here: false,
            layout: tessera_core::layout::LayoutId::Floating,
            tiled: 1,
            floating: 0,
        }
    }
    #[test]
    fn a_window_dropped_on_an_area_card_picks_that_area_in_its_row_pop_up() {
        use crate::toolkit::id::Surface;
        let list = NodeId::root(Surface::Preferences).child("list");
        let pop_up = TreeNode::new(
            list.keyed("row", "10").child("controls").child("move"),
            NodeKind::Choice,
        )
        .with_options(
            ["1", "2"].map(|key| ChoiceOption {
                key: key.into(),
                text: TextRef::verbatim(key),
                accessible_name: None,
            }),
            None,
        );
        let card = |area: &str| cards::card_id(&NodeId::root(Surface::Preferences), area);
        let dragged = dragged_window(&list.keyed("row", "10")).expect("a window row");
        let edit = |dragged: &str, area: &str| drop_edit(dragged, &card(area), [&pop_up]);
        assert_eq!(
            edit(&dragged, "2"),
            Some((pop_up.id.clone(), Edit::Choice(1)))
        );
        assert_eq!(edit(&dragged, "0"), None, "the window is in that area");
        assert_eq!(edit("10", "2"), None, "not a window");
        assert_eq!(edit("tessera-window:99", "2"), None, "no such row");
        assert_eq!(dragged_window(&list), None);
    }

    #[test]
    fn the_picture_band_of_a_card_fills_its_width_whatever_its_monitor() {
        let frame = thumbnail_frame(&card(), &DrawnValues::DEFAULT);
        assert_eq!(frame.cap_width, None);
        assert_eq!(frame.aspect, DrawnValues::DEFAULT.areas.thumbnail_aspect);
        assert_eq!(
            portrait_aspect(Some((1080, 1920)), &DrawnValues::DEFAULT),
            Some(DrawnValues::DEFAULT.areas.tall_aspect)
        );
        assert_eq!(
            portrait_aspect(Some((1920, 1080)), &DrawnValues::DEFAULT),
            None
        );
        assert_eq!(portrait_aspect(None, &DrawnValues::DEFAULT), None);
    }

    #[test]
    fn unnamed_areas_use_their_model_order_as_display_number() {
        let state = AreasState::new(vec![(7, String::new()), (42, String::new())], &[], 7);
        let TextArg::Text(number) = numbered(&state, 42) else {
            panic!("area ordinal is text");
        };
        assert_eq!(
            number,
            TextRef::new(tessera_i18n::ids::UI_WORKSPACE_NAME).arg("number", TextArg::Count(2))
        );
    }
    #[test]
    fn board_uses_the_related_gap_when_counting_cards() {
        let viewport = |width| Viewport {
            size: Size { width, height: 0 },
            compact: false,
        };
        assert_eq!(board_layout(viewport(351), 2).columns, 1);
        assert_eq!(board_layout(viewport(352), 2).columns, 2);
    }

    #[test]
    fn monitor_topology_selector_replaces_duplicate_selector_and_exposes_scope() {
        let topo = MonitorTopology {
            monitors: vec![
                MonitorRect {
                    id: 7,
                    name: "DP-1".to_owned(),
                    connector: None,
                    x: 0,
                    y: 0,
                    width: 2560,
                    height: 1440,
                    active: true,
                    focused: true,
                },
                MonitorRect {
                    id: 9,
                    name: "HDMI-1".to_owned(),
                    connector: None,
                    x: 2680,
                    y: 0,
                    width: 1920,
                    height: 1080,
                    active: false,
                    focused: false,
                },
            ],
        };
        let scope = topo.active_scope().expect("active monitor scope");
        assert_eq!(scope.scope_label(), "Áreas de trabalho em DP-1");
        assert_eq!(scope.resolution_label(), "2560×1440");
        assert_eq!(scope.list_heading("Main"), "Janelas em Main · DP-1");
        assert_eq!(
            topo.min_node_width(),
            <MonitorTopology as MonitorTopologySelector>::MIN_VERTICAL_NODE_WIDTH_PX
        );
    }
}

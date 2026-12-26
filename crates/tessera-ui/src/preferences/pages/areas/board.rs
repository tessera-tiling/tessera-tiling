// SPDX-License-Identifier: GPL-3.0-or-later
//! The board of areas and its layout.

use super::*;

/// How the board of area cards lays its cards out: as many cards a line holds as the page,
/// each at least [`BoardLayout::card_min_width`] wide. The libraries translate the unit and
/// decide nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BoardLayout {
    /// Cards on one line.
    pub columns: usize,
    /// The fewest cards a line holds on the narrowest page the window can shrink to
    /// ([`WindowSpec::tight_width`](crate::toolkit::layout::WindowSpec::tight_width)), never
    /// more than `columns`: the floor a library keeps, so the width that sets the count is
    /// never held up by the count it set before.
    pub least_columns: usize,
    /// The narrowest a card may be, in the unit of the page width given.
    pub card_min_width: u32,
}

pub fn board_layout(viewport: Viewport, cards: usize) -> BoardLayout {
    board_layout_scaled(viewport, cards, 100)
}

/// [`board_layout`] for a desktop text scale of `text_scale_percent` (100 = none): the card text
/// grows with the scale, so a card needs that much more width and fewer cards fit a line.
pub fn board_layout_scaled(
    viewport: Viewport,
    cards: usize,
    text_scale_percent: u32,
) -> BoardLayout {
    let card_min_width = DesignValues::metric(Measure::AreaCardMinWidth)
        .expect("AreaCardMinWidth is a product metric");
    let card_min_width = u32::try_from(
        (u64::from(card_min_width) * u64::from(text_scale_percent.max(100))).div_ceil(100),
    )
    .unwrap_or(u32::MAX);
    let columns = columns_at(viewport, card_min_width, cards);
    let narrowest = WindowSpec::PREFERENCES.viewport(Size {
        width: WindowSpec::PREFERENCES.tight_width(),
        height: 0,
    });
    BoardLayout {
        columns,
        least_columns: columns_at(narrowest, card_min_width, cards).min(columns),
        card_min_width,
    }
}

pub(super) fn columns_at(viewport: Viewport, card_min_width: u32, cards: usize) -> usize {
    let gap = u64::from(DesignValues::spacing(Spacing::Related));
    let least = u64::from(card_min_width) + gap;
    let fit = usize::try_from((u64::from(viewport.size.width) + gap) / least).unwrap_or(0);
    fit.min(cards).max(1)
}

/// The board layout for the cards declared in the tree.
pub fn board_layout_of(board: &TreeNode, viewport: Viewport) -> BoardLayout {
    board_layout(viewport, board.children.len())
}

/// [`board_layout_of`] for a desktop text scale of `text_scale_percent` (100 = none).
pub fn board_layout_of_scaled(
    board: &TreeNode,
    viewport: Viewport,
    text_scale_percent: u32,
) -> BoardLayout {
    board_layout_scaled(viewport, board.children.len(), text_scale_percent)
}

pub(super) fn board(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    cards: &[AreaCard],
    shown: Option<u32>,
    tabs: &MonitorTabs,
) -> TreeNode {
    let board = page.child("board");
    TreeNode::new(board.clone(), NodeKind::AreaBoard)
        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_AREA))
        .with_anchor(crate::view_model::pages::areas::BOARD_ANCHOR)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Stretch,
            gap: Some(Spacing::Related),
            wrap: true,
            // As many columns as fit cards of at least `AreaCardMinWidth`.
            grid: Some((Measure::AreaCardMinWidth, u32::MAX)),
            // The compact window breaks its lines as the wide one: two cards a line at the narrowest width the window holds.
            compact: Compact::Keep,
            // Under the monitor tabs the board sits a related gap away, as one block.
            lead: Some(if tabs.shown() {
                Spacing::Related
            } else {
                Spacing::Section
            }),
            ..LayoutSpec::of(NodeKind::AreaBoard)
        })
        .with_children(
            cards
                .iter()
                .map(|card| area_card(bindings, &board, state, model, card, shown, tabs.tab())),
        )
}

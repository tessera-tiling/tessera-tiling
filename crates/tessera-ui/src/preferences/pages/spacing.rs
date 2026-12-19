// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Spacing" page of the Preferences window: the spacing between windows and
//! at the screen edges, the area the panels leave, and the title bars.
//!
//! The picture of the spacing is the first thing on the page ([`previews::spacing_preview`]):
//! it draws the margins and the distances the rows below hold, so the tree carries no measure
//! of its own. The margins are the model's controls, with one thing the model does not carry:
//! "adjust each side" swaps the one distance for a field per side, and it starts on when the
//! saved values differ ([`SettingsState`](super::settings_state::SettingsState)). Every text is
//! a catalog id. The controls the page lists are built here too.

use crate::view_model::draft::spacing::SCREEN_EDGES;

use super::previews;
use super::rows::{RowsError, row_at, rows, set_apart};
use crate::preferences::edit::{ControlId, sides_row_shown};
use crate::preferences::navigation::SectionId;
use crate::preferences::{layout_message, mean_margin};
use crate::toolkit::component::{
    Look, NodeKind, NodeState, PreviewSpacing, TextArg, TextRef, TreeNode,
};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::fold::{Fold, FoldState};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Weight};
use crate::toolkit::names::{Spacing, Text};
use crate::toolkit::profile::Profile;
use crate::view_model::PreferencesPage;

/// The row "adjust each side" is not a control of the model: it swaps the rows above it and is
/// saved nowhere, so it carries this key of its own.
const SIDES_ROW: &str = "spacing.padding-sides";
/// The note that heads the fields of the four sides.
const EACH_SIDE: &str = "padding-each-side";
/// The key of the group that holds the four fields of the sides.
const EDGES: &str = "padding-sides";

/// The id of the page under `content`; every node of the page hangs from it.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SectionId::Spacing.id())
}

/// The id of the node that edits one distance per side: what a peer reports when the reader
/// turns "adjust each side" on or off.
pub fn sides_id(content: &NodeId) -> NodeId {
    card_id(edges_id(content))
        .keyed("row", SIDES_ROW)
        .child("control")
}

/// The id of the card that holds the rows of a group.
fn card_id(group: NodeId) -> NodeId {
    group.child("card")
}

/// The id of the group that holds the distance at the screen edges.
fn edges_id(content: &NodeId) -> NodeId {
    page_id(content).keyed("group", SCREEN_EDGES.as_str())
}

/// The page, a group under `content`: the picture of the spacing, then the groups and rows of
/// the controls in page order, with the margins of the screen edges the page swaps itself.
pub fn page<P: Profile>(
    content: &NodeId,
    page: &PreferencesPage,
    sides: bool,
    spacing: PreviewSpacing,
    drawn: &DrawnValues,
) -> Result<TreeNode, RowsError> {
    page_with_folds::<P>(content, page, sides, spacing, drawn, &FoldState::default())
}

/// [`page`] with the open state of its folds: the "More options" fold of the screen edges
/// stays open or closed as the reader left it.
pub fn page_with_folds<P: Profile>(
    content: &NodeId,
    page: &PreferencesPage,
    sides: bool,
    spacing: PreviewSpacing,
    drawn: &DrawnValues,
    folds: &FoldState,
) -> Result<TreeNode, RowsError> {
    let id = page_id(content);
    let mut nodes = rows::<P>(&id, page)?;
    for node in &mut nodes {
        if node.id == edges_id(content) {
            margins::<P>(node, page, sides)?;
            fold_more_options(node, folds);
        }
    }
    // Keep the page picture's distance separate from the section gap.
    if let Some(first) = nodes.first_mut() {
        first.layout.lead = Some(Spacing::BelowPagePicture);
    }
    let preview = previews::spacing_preview(&id, spacing, drawn)
        .with_accessible_name(preview_name(page, spacing));
    Ok(TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(preview)
        .with_children(nodes))
}

/// What the picture of the spacing says to a screen reader: the layout in use and the distances
/// it draws, the edges as their mean.
fn preview_name(page: &PreferencesPage, spacing: PreviewSpacing) -> TextRef {
    let unit = page
        .controls
        .iter()
        .find(|control| control.id == ControlId::TilingGap.id())
        .and_then(|control| control.unit_message)
        .expect("the spacing preview requires the tiling-gap unit");
    let edges = spacing.margins;
    let mean = mean_margin(edges);
    TextRef::new(tessera_i18n::ids::UI_SPACING_PREVIEW_ALT)
        .arg(
            "layout",
            TextArg::Text(TextRef::new(layout_message(spacing.layout))),
        )
        .arg("gap", TextArg::Count(i64::from(spacing.gap.unwrap_or(0))))
        .arg("edge", TextArg::Count(i64::from(mean)))
        .arg("unit", TextArg::Text(TextRef::new(unit)))
}

/// The rows of the screen edges that most readers leave alone (smart outer spacing and the
/// built-in display exception) go under a closed "More options" fold at the end of the card.
fn fold_more_options(group: &mut TreeNode, folds: &FoldState) {
    let Some(card) = group
        .children
        .iter_mut()
        .find(|child| child.kind == NodeKind::Card)
    else {
        return;
    };
    let folded = [ControlId::SmartGaps.id(), ControlId::DisablePadding.id()];
    let (mut body, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut card.children)
        .into_iter()
        .partition(|row| row.id.key("row").is_some_and(|key| folded.contains(&key)));
    card.children = rest;
    if body.is_empty() {
        return;
    }
    let fold = Fold::new(
        card.id.child("more-options"),
        TextRef::new(tessera_i18n::ids::UI_FOLD_MORE_OPTIONS),
        TextRef::new(tessera_i18n::ids::UI_FOLD_SPACING_MORE_SUMMARY),
        false,
    );
    // The folded rows hang from the fold: their ids move under it.
    for row in &mut body {
        let from = row.id.clone();
        let key = from.key("row").unwrap_or_default().to_owned();
        super::layouts::move_under(row, &from, &fold.id.keyed("row", key));
    }
    card.children.push(
        // The fold stands in the card as its last row: padded, a line above it.
        fold.node(folds, body)
            .with_look(Look::FormRow)
            .with_layout(LayoutSpec {
                compact: Compact::Stack,
                divider: true,
                ..LayoutSpec::of(NodeKind::Fold)
            }),
    );
}

/// The rows of the screen-edge distance: the one distance, or the heading and the four fields
/// of the sides, then the switch that swaps them and the rows that follow it. The rows a page
/// swaps are left out ([`sides_row_shown`]), so the page never shows two ways to edit the same
/// value.
///
/// The fields are two to a line: a group of two pairs, each pair a
/// group of two fields. The group runs the pairs side by side, which makes four to a line, and
/// turns them into two lines in the compact form (`Compact::Stack`); a pair always keeps its two
/// fields on one line.
fn margins<P: Profile>(
    group: &mut TreeNode,
    page: &PreferencesPage,
    sides: bool,
) -> Result<(), RowsError> {
    // The rows of the group sit in its card.
    let Some(card) = group
        .children
        .iter_mut()
        .find(|child| child.kind == NodeKind::Card)
    else {
        return Ok(());
    };
    let mut distance = Vec::new();
    let mut fields = Vec::new();
    let mut rest = Vec::new();
    for row in std::mem::take(&mut card.children) {
        let key = row.id.key("row");
        if key.is_some_and(|key| !sides_row_shown(key, sides)) {
            continue;
        }
        match key {
            Some(key) if key == ControlId::TilingPadding.id() => distance.push(row),
            Some(key) if is_side(key) => fields.push(key.to_owned()),
            _ => rest.push(row),
        }
    }
    let mut head = Vec::new();
    if sides {
        let mut heading = TreeNode::new(card.id.keyed("row", EACH_SIDE), NodeKind::ListRow)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_PADDING_EACH_SIDE));
        heading.layout.axis = Axis::Vertical;
        heading.layout.align = Align::Stretch;
        heading.layout.gap = Some(Spacing::Related);
        heading.layout.text = Some(Text::Body);
        heading.layout.weight = Weight::Medium;
        heading
            .children
            .extend(sides_group::<P>(&heading.id, page, &fields)?);
        head.push(heading);
    } else {
        head.extend(distance);
    }
    head.push(sides_switch(&card.id, sides));
    head.extend(rest);
    card.children = set_apart(head);
    Ok(())
}

/// Whether the row `key` is the field of one side.
fn is_side(key: &str) -> bool {
    matches!(
        ControlId::parse(key),
        Some(
            ControlId::PaddingTop
                | ControlId::PaddingRight
                | ControlId::PaddingBottom
                | ControlId::PaddingLeft
        )
    )
}

/// The group of the side fields under `card`: paired in twos (top with right, bottom with left),
/// the pairs on one line in the wide form and one over the other in the compact form.
fn sides_group<P: Profile>(
    card: &NodeId,
    page: &PreferencesPage,
    fields: &[String],
) -> Result<Option<TreeNode>, RowsError> {
    if fields.is_empty() {
        return Ok(None);
    }
    let group = card.keyed("group", EDGES);
    let build_row = |parent: &NodeId, key: &str| -> Result<Option<TreeNode>, RowsError> {
        let Some(control) = page.controls.iter().find(|control| control.id == key) else {
            return Ok(None);
        };
        let mut row = row_at::<P>(&parent.keyed("row", key), control)?;
        side_field(&mut row);
        Ok(Some(row))
    };

    let mut pairs = Vec::new();
    for (index, keys) in fields.chunks(2).enumerate() {
        let name = ["top-right", "bottom-left"]
            .get(index)
            .copied()
            .unwrap_or_else(|| keys[0].as_str());
        let pair = group.keyed("group", name);
        let mut rows = Vec::new();
        for key in keys {
            if let Some(row) = build_row(&pair, key)? {
                rows.push(row);
            }
        }
        pairs.push(
            TreeNode::new(pair, NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    gap: Some(Spacing::Related),
                    size: SizeRule::Fill,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(rows),
        );
    }
    Ok(Some(
        TreeNode::new(group, NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                gap: Some(Spacing::Related),
                compact: Compact::Stack,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_children(pairs),
    ))
}

/// A side: its label over a plain number box, the box as wide as its
/// column, and no unit beside it (the name a reader hears keeps the unit).
fn side_field(row: &mut TreeNode) {
    row.layout = LayoutSpec {
        axis: Axis::Vertical,
        align: Align::Stretch,
        size: SizeRule::Fill,
        text: Some(Text::Caption),
        weight: Weight::Regular,
        ..row.layout
    };
    row.children.retain(|child| child.kind != NodeKind::Info);
    for field in &mut row.children {
        if field.kind == NodeKind::Number {
            field.box_only = true;
            field.layout.size = SizeRule::Fill;
        }
    }
}

/// The "adjust each side" row: one switch, its explanation and the value it shows.
fn sides_switch(card: &NodeId, sides: bool) -> TreeNode {
    let row = card.keyed("row", SIDES_ROW);
    TreeNode::new(row.clone(), NodeKind::ListRow)
        // A switch stays at the end of its row in the narrow window.
        .with_layout(LayoutSpec {
            compact: Compact::Keep,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_PADDING_SIDES))
        .with_child(
            TreeNode::new(row.child("description"), NodeKind::Note)
                .with_text(TextRef::new(tessera_i18n::ids::UI_TOOLTIP_PADDING_SIDES)),
        )
        .with_child(
            TreeNode::new(row.child("control"), NodeKind::Switch)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_PADDING_SIDES))
                .with_state(NodeState::Checked(sides))
                .with_described_by([row.child("description")]),
        )
}

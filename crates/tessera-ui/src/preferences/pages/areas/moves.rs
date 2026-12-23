// SPDX-License-Identifier: GPL-3.0-or-later
//! Moving windows between areas: the selection bar, the move and its toast.

use super::super::rows::{LINE_ROW, group_card};
use super::*;

/// The bar of the selection: how many windows are selected, where to move them, and the
/// button that drops the selection. It exists only while a window is selected.
pub(super) fn selection_bar(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    windows: &[AreaWindow],
) -> Option<TreeNode> {
    state.has_selection().then(|| {
        let bar = page.child("selection");
        let selected = state.selected_count();
        let shown = windows
            .iter()
            .filter(|window| state.is_selected(window.window))
            .count();
        let hidden = selected.saturating_sub(shown);
        let summary = if hidden == 0 {
            TextRef::new(tessera_i18n::ids::UI_AREAS_SELECTED).arg("count", count(selected))
        } else {
            TextRef::new(tessera_i18n::ids::UI_AREAS_SELECTED_HIDDEN)
                .arg("count", count(selected))
                .arg("hidden", count(hidden))
        };
        let offered = if state.offers_moves(model) {
            destinations(state, state.destinations().iter().map(|(id, _)| *id))
        } else {
            Vec::new()
        };
        let move_to = (!offered.is_empty()).then(|| {
            bindings
                .control(bar.child("move"), NodeKind::Choice, Message::Move)
                .with_text(TextRef::new(areas_text::MOVE_TO))
                .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_AREAS_MOVE_SELECTED_TO))
                .with_options(offered, None)
        });
        TreeNode::new(bar.clone(), NodeKind::Group)
            .with_look(Look::SelectionBar)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                // The bar floats over the bottom of the page (`.bulk` is sticky, bottom 14).
                hang: Some(Hang::Bottom {
                    gap: Spacing::Float,
                    sides: Spacing::Page,
                }),
                // It stands in the column of the page, as wide as it (`.bulk` is inside `.page`).
                max_width: Some(Measure::PageColumnMaxWidth),
                centered: true,
                // Narrow, the count and the buttons stand one under the other, the count in
                // full (`.bulk` wraps its flex line).
                compact: Compact::Stack,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                TreeNode::new(bar.child("count"), NodeKind::Info)
                    .with_text(summary)
                    .with_live(crate::toolkit::component::Live::Polite)
                    .with_layout(LayoutSpec {
                        size: SizeRule::Fill,
                        // `.bulk span { font-weight: 600 }`.
                        weight: Weight::Semibold,
                        ..LayoutSpec::of(NodeKind::Info)
                    }),
            )
            .with_children(move_to)
            .with_child(
                bindings
                    .control(bar.child("clear"), NodeKind::Button, Message::Clear)
                    .with_text(TextRef::new(areas_text::CLEAR_SELECTION)),
            )
    })
}

/// The toast that says what the last move did, with the undo while there is one to offer.
pub(super) fn moved_toast(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &AreasState,
    outcome: &AreaMoveOutcome,
) -> TreeNode {
    let text = TextRef::new(outcome.message_id())
        .arg("moved", count(outcome.moved))
        .arg("failed", count(outcome.failed))
        .arg("area", destination_arg(state, outcome.destination))
        .arg(
            "app",
            TextArg::Data(outcome.app.clone().unwrap_or_default()),
        );
    let level = if outcome.failed > 0 {
        Level::Failure
    } else {
        Level::Info
    };
    let undo = state
        .has_undo()
        .then(|| TextRef::new(tessera_i18n::ids::UI_AREAS_UNDO));
    if undo.is_some() {
        bindings
            .0
            .insert(page.keyed("toast", "moved").child("action"), Message::Undo);
    }
    notices::toast(page, "moved", level, text, undo)
}

/// The id of the group of the switch that says what a move does beside moving, under `page`.
pub(super) fn on_move_id(page: &NodeId) -> NodeId {
    page.child("on-move")
}

/// What a move does beside moving: whether the view follows the window to the area it went
/// to, as any page row holds a switch, with the line under it that says what it does when off. The
/// group exists only while windows move between areas and the session can follow them: with no
/// area to go to there is nothing to follow.
pub(super) fn on_move(
    bindings: &mut Bindings,
    page: &NodeId,
    model: &PreferencesModel,
) -> Option<TreeNode> {
    let general = &model.general;
    let control = ControlId::FollowThrown;
    if destination_unavailable(model).is_some() || !general.control_offered(control.id()) {
        return None;
    }
    let group = on_move_id(page);
    let card = group.child("card");
    let row = card.keyed("row", control.id());
    let title = TextRef::new(control.label_id());
    let on = general.follow_space_thrown_windows;
    let mut rows = vec![
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_layout(LINE_ROW)
            .with_text(title.clone())
            .with_child(
                TreeNode::new(row.child("description"), NodeKind::Note).with_text(TextRef::new(
                    tessera_i18n::ids::UI_TOOLTIP_FOLLOW_SPACE_THROWN_WINDOWS,
                )),
            )
            .with_child(
                bindings
                    .control(
                        row.child("control"),
                        NodeKind::Switch,
                        Message::Follow(control),
                    )
                    .with_text(title)
                    .with_state(NodeState::Checked(on))
                    .with_anchor(control.id())
                    .with_described_by([row.child("description")]),
            ),
    ];
    let back_control = ControlId::WorkspaceAutoBackAndForth;
    if general.control_offered(back_control.id()) {
        let back_row = card.keyed("row", back_control.id());
        let back_title = TextRef::new(back_control.label_id());
        let back_on = general.workspace_auto_back_and_forth;
        rows.push(
            TreeNode::new(back_row.clone(), NodeKind::ListRow)
                .with_layout(LINE_ROW)
                .with_text(back_title.clone())
                .with_child(
                    TreeNode::new(back_row.child("description"), NodeKind::Note).with_text(
                        TextRef::new(
                            tessera_i18n::ids::UI_WORKSPACE_AUTO_BACK_AND_FORTH_DESCRIPTION,
                        ),
                    ),
                )
                .with_child(
                    bindings
                        .control(
                            back_row.child("control"),
                            NodeKind::Switch,
                            Message::Follow(ControlId::WorkspaceAutoBackAndForth),
                        )
                        .with_text(back_title)
                        .with_state(NodeState::Checked(back_on))
                        .with_anchor(back_control.id())
                        .with_described_by([back_row.child("description")]),
                ),
        );
    }
    let title = TextRef::new(tessera_i18n::ids::UI_SECTION_AREAS_ON_MOVE);
    Some(
        group_card(group, Some(title), rows).with_layout(LayoutSpec {
            lead: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        }),
    )
}

/// The follow control a switch `node` of the page changes, `None` for any other node.
pub fn follow_control(node: &NodeId) -> Option<ControlId> {
    ControlId::parse(node.key("row")?).filter(|control| {
        matches!(
            control,
            ControlId::ReturnMonitor
                | ControlId::FollowThrown
                | ControlId::WorkspaceAutoBackAndForth
        )
    })
}

pub(crate) fn return_monitor_description(model: &PreferencesModel) -> tessera_i18n::Message {
    if destination_unavailable(model).is_none()
        && model.general.control_offered(ControlId::FollowThrown.id())
    {
        tessera_i18n::ids::UI_RETURN_MONITOR_WORKSPACE
    } else {
        tessera_i18n::ids::UI_RETURN_MONITOR_PLACE
    }
}

pub(super) fn monitor_return(
    bindings: &mut Bindings,
    page: &NodeId,
    model: &PreferencesModel,
) -> TreeNode {
    let group = page.child("monitor-return");
    let control = ControlId::ReturnMonitor;
    let row = group.child("card").keyed("row", control.id());
    let title = TextRef::new(control.label_id());
    let switch = bindings
        .control(
            row.child("control"),
            NodeKind::Switch,
            Message::Follow(control),
        )
        .with_text(title.clone())
        .with_state(NodeState::Checked(
            model.general.return_windows_with_monitor,
        ))
        .with_anchor(control.id())
        .with_described_by([row.child("description")]);
    let setting = TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_layout(LINE_ROW)
        .with_text(title)
        .with_child(
            TreeNode::new(row.child("description"), NodeKind::Note)
                .with_text(TextRef::new(return_monitor_description(model))),
        )
        .with_child(switch);
    group_card(
        group,
        Some(TextRef::new(tessera_i18n::ids::UI_SECTION_RETURN_MONITORS)),
        vec![setting],
    )
    .with_layout(LayoutSpec {
        lead: Some(Spacing::Section),
        ..LayoutSpec::of(NodeKind::Group)
    })
}

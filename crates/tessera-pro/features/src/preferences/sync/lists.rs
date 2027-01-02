// SPDX-License-Identifier: Elastic-2.0
//! Settings that travel and settings that stay on this computer.

use super::{note, pro_ids};
use crate::preferences::list_card;
use tessera_core::actions::keys::BaseModifier;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::rows::form_row;
use tessera_ui::toolkit::component::{NodeKind, TextRef, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Span};
use tessera_ui::toolkit::names::{Color, Measure, Spacing};

/// The base keys of one system (`.folder-sync-keys`): its name in a column that the lines share by
/// its least width, then the keys.
fn system_keys(id: NodeId, system: TextRef, keys: String) -> TreeNode {
    let name = note(id.child("system"), system).with_layout(LayoutSpec {
        size: SizeRule::AtLeast(Measure::MonitorNameMinWidth),
        ..LayoutSpec::of(NodeKind::Note)
    });
    let keys = note(id.child("keys"), TextRef::verbatim(keys)).with_layout(LayoutSpec {
        size: SizeRule::Fill,
        ink: Some(Color::Text),
        ..LayoutSpec::of(NodeKind::Note)
    });
    TreeNode::new(id, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            span: Span::Full,
            gap: Some(Spacing::RowCompact),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children([name, keys])
}

pub(super) fn lists(page: &NodeId, model: &PreferencesModel) -> TreeNode {
    let split = page.child("lists");
    use pro_ids::*;
    use tessera_ui::preferences::{ModifierNames, modifier_label};
    let localizer = model.localizer();
    let card = |id: &'static str, title, items: &[_]| {
        let id = split.child(id);
        let rows = items
            .iter()
            .enumerate()
            .map(|(i, key)| {
                let row = id.child("card").keyed("item", i.to_string());
                let mut lines = vec![
                    TreeNode::new(row.child("copy").child("label"), NodeKind::Info)
                        .with_text(TextRef::new(*key)),
                ];
                let detail = match *key {
                    UI_SYNC_SHORTCUTS => Some(UI_SYNC_SHORTCUTS_NOTE),
                    UI_SYNC_MONITORS => Some(UI_SYNC_MONITORS_NOTE),
                    UI_SYNC_EDGES => Some(UI_SYNC_EDGES_NOTE),
                    UI_SYNC_STYLE => Some(UI_SYNC_STYLE_NOTE),
                    UI_SYNC_TILING => Some(UI_SYNC_TILING_NOTE),
                    _ => None,
                };
                if let Some(detail) = detail {
                    lines.push(note(row.child("copy").child("note"), TextRef::new(detail)));
                }
                if *key == UI_SYNC_SHORTCUTS
                    && let Some(keys) = &model.shortcuts.modifier_groups[0]
                {
                    for (system, names) in [
                        (UI_SYNC_MACOS, ModifierNames::Glyphs),
                        (UI_SYNC_WINDOWS, ModifierNames::Win),
                        (UI_SYNC_LINUX, ModifierNames::Super),
                    ] {
                        let labels = keys
                            .iter()
                            .map(|k| {
                                let label = modifier_label(k, names, &localizer);
                                if names == ModifierNames::Glyphs
                                    && let Some(key) = BaseModifier::from_alias(k)
                                {
                                    let name = match key {
                                        BaseModifier::Control => UI_SYNC_CONTROL,
                                        BaseModifier::Alt => UI_SYNC_OPTION,
                                        BaseModifier::Shift => UI_SYNC_SHIFT,
                                        BaseModifier::Super => UI_SYNC_COMMAND,
                                    };
                                    format!("{} {label}", localizer.text(name.as_str()))
                                } else {
                                    label
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" + ");
                        lines.push(system_keys(
                            row.child("copy").child(system.as_str()),
                            TextRef::new(system),
                            labels,
                        ));
                    }
                }
                form_row(row, lines, [])
            })
            .collect();
        let mut card = list_card(id, Some(TextRef::new(title)), rows);
        card.layout.size = SizeRule::Fill;
        card
    };
    TreeNode::new(split.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Start,
            compact: Compact::Stack,
            gap: Some(Spacing::Float),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children([
            card(
                "shared",
                UI_SYNC_SHARED,
                &[
                    UI_SYNC_LAYOUTS,
                    UI_SYNC_RULES,
                    UI_SYNC_GAP,
                    UI_SYNC_SHORTCUTS,
                    UI_SYNC_SESSIONS,
                ],
            ),
            card(
                "local",
                UI_SYNC_LOCAL,
                &[
                    UI_SYNC_MONITORS,
                    UI_SYNC_EDGES,
                    UI_SYNC_STYLE,
                    UI_SYNC_TILING,
                    UI_SYNC_PATHS,
                    UI_SYNC_PERMISSIONS,
                ],
            ),
        ])
}

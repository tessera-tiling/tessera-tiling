// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The "Copy Markdown" button id on the shortcuts cheat sheet.
pub fn cheat_sheet_copy_button(window: &NodeId) -> NodeId {
    sheet_id(window, CHEAT_SHEET_KEY).child("copy-markdown")
}

/// The keyboard shortcuts cheat sheet grouped by section with keycaps and a "Copy Markdown" button.
pub fn shortcuts_cheat_sheet(window: &NodeId, entries: &[CheatSheetEntry]) -> TreeNode {
    let id = sheet_id(window, CHEAT_SHEET_KEY);
    let mut section_order: Vec<tessera_i18n::Message> = Vec::new();
    for entry in entries {
        if !section_order.contains(&entry.section) {
            section_order.push(entry.section);
        }
    }
    let groups: Vec<TreeNode> = section_order
        .into_iter()
        .map(|section| {
            let group_id = id.keyed("section", section.as_str());
            let rows: Vec<TreeNode> = entries
                .iter()
                .filter(|entry| entry.section == section)
                .enumerate()
                .map(|(index, entry)| {
                    let row_id = group_id.keyed("row", index.to_string());
                    let caps = TreeNode::new(row_id.child("keycaps"), NodeKind::Group)
                        .with_layout(LayoutSpec {
                            axis: Axis::Horizontal,
                            gap: Some(Spacing::Tight),
                            ..LayoutSpec::of(NodeKind::Group)
                        })
                        .with_children(entry.keycaps.iter().enumerate().map(|(cap_idx, cap)| {
                            TreeNode::new(
                                row_id.child("keycaps").keyed("cap", cap_idx.to_string()),
                                NodeKind::Info,
                            )
                            .with_look(Look::Tag(TagTone::Muted))
                            .with_text(TextRef::verbatim(cap))
                        }));
                    TreeNode::new(row_id, NodeKind::ListRow)
                        .with_look(Look::ShortcutRow)
                        .with_layout(LayoutSpec {
                            divider: index > 0,
                            ..LayoutSpec::of(NodeKind::ListRow)
                        })
                        .with_text(TextRef::verbatim(&entry.label))
                        .with_child(caps)
                })
                .collect();
            TreeNode::new(group_id.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    gap: Some(Spacing::Tight),
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(group_id.child("heading"), NodeKind::Info)
                        .with_text(TextRef::new(section))
                        .with_layout(LayoutSpec {
                            weight: Weight::Semibold,
                            ..LayoutSpec::of(NodeKind::Info)
                        }),
                )
                .with_children(rows)
        })
        .collect();
    let copy_button = TreeNode::new(cheat_sheet_copy_button(window), NodeKind::Button)
        .with_symbol(Symbol::Copy)
        .with_text(TextRef::new(
            tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET_COPY,
        ))
        .with_prominent();
    let mut s = sheet(
        window,
        CHEAT_SHEET_KEY,
        TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET_TITLE),
        groups.into_iter().chain(std::iter::once(copy_button)),
    );
    s.layout.size = SizeRule::Metric(Measure::WideDialogWidth);
    s.layout.scrolls = true;
    s
}

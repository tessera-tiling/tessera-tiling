// SPDX-License-Identifier: Elastic-2.0
//! Permission rows use the same effective set as edits.
use super::*;
use tessera_mcp::policy::{Grant, grants};
use tessera_ui::preferences::mcp_levels::{Action, Permissions};

pub(crate) const LEVELS: [&str; 3] = ["none", "see", "change"];
pub(crate) fn actions(workspaces: bool) -> Vec<Action<'static>> {
    grants()
        .filter(|g| workspaces || !g.needs_workspaces)
        .map(|g| {
            (
                g.name,
                g.subject,
                g.class == tessera_core::mcp::ToolClass::Mutate,
            )
        })
        .collect()
}

pub(super) fn label(key: &'static str) -> TextRef {
    TextRef::new(tessera_i18n::Message::from_bundle(key))
}
pub(super) fn copy(
    row: &NodeId,
    title: TextRef,
    detail: TextRef,
    expanded: Option<bool>,
) -> TreeNode {
    let id = row.child("copy");
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            gap: Some(Spacing::RowDescription),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(
                id.child("title"),
                if expanded.is_some() {
                    NodeKind::Button
                } else {
                    NodeKind::Info
                },
            )
            .with_state(expanded.map_or(NodeState::default(), NodeState::Checked))
            .with_text(title),
        )
        .with_child(
            TreeNode::new(id.child("description"), NodeKind::Note)
                .with_text(detail)
                .with_look(Look::Help),
        )
}

fn action(card: &NodeId, g: Grant, p: &Permissions<'_>) -> TreeNode {
    let batch = g.subject == "batch";
    let row = card.keyed("row", if batch { "apply-batch" } else { g.name });
    let name = label(g.name_text_id);
    let detail = if batch {
        label("ui-mcp-batch-help")
    } else {
        TextRef::verbatim(g.name.to_owned())
    };
    let mut control = TreeNode::new(row.keyed("tool", g.name), NodeKind::Switch)
        .with_accessible_name(name.clone())
        .with_state(NodeState::Checked(p.allows(g.name)));
    if !batch {
        control = control.with_look(Look::Checkbox);
    }
    TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_look(Look::FormRow)
        .with_child(copy(&row, name, detail, None))
        .with_child(control)
}

pub(super) fn rows(
    page: &NodeId,
    model: &PreferencesModel,
    folds: &FoldState,
    refused: bool,
) -> Vec<TreeNode> {
    let general = &model.general;
    let workspaces = general.workspace_assignments_unsupported.is_none();
    let loc = model.localizer();
    let all = actions(workspaces);
    let p = Permissions::new(&all, general.mcp_mode, &general.mcp_allowed_tools);
    let group = page.keyed("group", "ui-mcp-tools-title");
    let card = group.child("card");
    let mut rows = Vec::new();
    let mut summary = Vec::new();
    for subject in ["windows", "layouts", "places", "settings"] {
        let key = if !workspaces && subject == "places" {
            "monitors"
        } else {
            subject
        };
        let title = loc.text(format!("ui-mcp-subject-{key}"));
        let row = card.keyed("row", subject);
        let id = row.child("level");
        let level = p.level(subject);
        let mut levels = TreeNode::new(id.clone(), NodeKind::Group)
            .with_look(Look::Levels)
            .with_accessible_name(TextRef::verbatim(title.clone()))
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                wrap: true,
                ..LayoutSpec::of(NodeKind::Group)
            });
        let mut detail = String::new();
        for (index, key) in LEVELS.iter().enumerate() {
            let text = loc.text(format!("ui-mcp-level-{key}"));
            let mut chip = TreeNode::new(id.keyed("level", *key), NodeKind::Chip)
                .with_text(TextRef::verbatim(text.clone()))
                .with_accessible_name(TextRef::verbatim(format!("{title} — {text}")))
                .with_state(NodeState::Checked(level == index));
            if index == level {
                chip = chip.with_prominent();
                detail = text;
            }
            // The page locks its switches while the file is broken; a chip is a filter elsewhere.
            if model.configuration_fault.is_some() {
                chip.enabled = false;
                chip.disabled_reason = Some(TextRef::new(ids::ERROR_CONFIG_PAUSED));
            }
            levels.children.push(chip);
        }
        let visible = grants()
            .filter(|g| g.subject == subject && (workspaces || !g.needs_workspaces))
            .collect::<Vec<_>>();
        let relevant = visible
            .iter()
            .filter(|g| level == 2 || level == 1 && g.class == tessera_core::mcp::ToolClass::Read)
            .count();
        let count = visible.iter().filter(|g| p.allows(g.name)).count();
        if count < relevant {
            detail = format!("{detail} ({count}/{relevant})");
        }
        summary.push(loc.text_with(
            [
                "ui-mcp-no-subject",
                "ui-mcp-see-subject",
                "ui-mcp-change-subject",
            ][level],
            &tessera_i18n::fluent_args!["subject"=>title.clone()],
        ));
        let open = folds.is_open(&row, false);
        rows.push(
            TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_look(Look::FormRow)
                .with_child(copy(
                    &row,
                    TextRef::verbatim(title),
                    TextRef::verbatim(detail),
                    Some(open),
                ))
                .with_child(levels),
        );
        if open {
            // Beside the row, so it hangs from the card.
            let panel = card.keyed("actions", subject);
            rows.push(
                TreeNode::new(panel.clone(), NodeKind::Group)
                    .with_children(visible.into_iter().map(|g| action(&panel, g, &p))),
            );
        }
    }
    if p.control()
        && let Some(batch) = grants().find(|g| g.subject == "batch")
    {
        rows.push(action(&card, batch, &p));
    }
    let prefix = if general.mcp_enabled {
        String::new()
    } else {
        format!("{} ", loc.text("ui-mcp-when-on"))
    };
    let result = TreeNode::new(group.child("result"), NodeKind::Note)
        .with_text(TextRef::verbatim(format!("{prefix}{}", summary.join(" "))))
        .with_live(Live::Polite);
    let mut tools = TreeNode::new(group.clone(), NodeKind::Group)
        .with_anchor("agents.tools")
        .with_text(label("ui-mcp-tools-title"))
        .with_heading(HeadingLevel::Two)
        .with_child(result);
    if refused {
        tools.children.push(
            TreeNode::new(group.child("error"), NodeKind::Note)
                .with_text(label("ui-mcp-keep-one"))
                .with_live(Live::Polite),
        );
    }
    let mut groups = vec![tools.with_child(card_at(card, rows))];
    let unknown = unknown_names(general);
    if !unknown.is_empty() {
        let id = page.keyed("group", "ui-mcp-unknown-title");
        let card = id.child("card");
        let rows = unknown
            .into_iter()
            .map(|g| {
                let row = card.keyed("row", g.name.clone());
                TreeNode::new(row.clone(), NodeKind::ListRow)
                    .with_look(Look::FormRow)
                    .with_child(copy(
                        &row,
                        TextRef::verbatim(g.name.clone()),
                        label("ui-mcp-no-access"),
                        None,
                    ))
                    .with_child(
                        TreeNode::new(row.keyed("remove", g.name), NodeKind::Button)
                            .with_text(label("ui-mcp-remove")),
                    )
            })
            .collect();
        groups.push(
            TreeNode::new(id, NodeKind::Group)
                .with_text(label("ui-mcp-unknown-title"))
                .with_heading(HeadingLevel::Two)
                .with_child(card_at(card, rows)),
        );
    }
    groups
}

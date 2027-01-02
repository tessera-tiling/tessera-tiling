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
    let heading = if let Some(open) = expanded {
        TreeNode::new(id.child("title"), NodeKind::Button)
            .with_layout(LayoutSpec {
                flush: true,
                ..LayoutSpec::of(NodeKind::Button)
            })
            .with_look(Look::Borderless)
            .with_state(NodeState::Checked(open))
    } else {
        TreeNode::new(id.child("title"), NodeKind::Info)
    };
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            gap: Some(Spacing::RowDescription),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(heading.with_text(title))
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

/// Use the same visible permissions for the row descriptions and the live summary.
#[derive(Default)]
struct Summary {
    by_level: [Vec<String>; 3],
    exceptions: Vec<String>,
}

impl Summary {
    fn text(&self, loc: &Localizer, enabled: bool) -> String {
        let [none, see, change] = &self.by_level;
        let mut lines = Vec::new();
        let list = |key, words: &[String]| {
            loc.text_with(
                key,
                &tessera_i18n::fluent_args!["subject"=>words.join(", ")],
            )
        };
        if change.is_empty() && none.is_empty() {
            lines.push(loc.text(if enabled {
                "ui-mcp-all-see"
            } else {
                "ui-mcp-all-see-off"
            }));
        } else {
            if !change.is_empty() {
                lines.push(list(
                    if enabled {
                        "ui-mcp-change-subject"
                    } else {
                        "ui-mcp-change-off"
                    },
                    change,
                ));
            }
            if !see.is_empty() {
                let key = if !change.is_empty() {
                    "ui-mcp-only-see"
                } else if enabled {
                    "ui-mcp-see-subject"
                } else {
                    "ui-mcp-see-off"
                };
                lines.push(list(key, see));
            }
            if !none.is_empty() {
                lines.push(list("ui-mcp-no-subject", none));
            }
        }
        if !self.exceptions.is_empty() {
            lines.push(list("ui-mcp-exceptions", &self.exceptions));
        }
        lines.join(" ")
    }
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
    let mut summary = Summary::default();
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
                span_compact: Span::Full,
                ..LayoutSpec::of(NodeKind::Group)
            });
        for (index, key) in LEVELS.iter().enumerate() {
            let text = loc.text(format!("ui-mcp-level-{key}"));
            let mut chip = TreeNode::new(id.keyed("level", *key), NodeKind::Chip)
                .with_layout(LayoutSpec {
                    size: SizeRule::AtLeast(Measure::LevelMinWidth),
                    ..LayoutSpec::of(NodeKind::Chip)
                })
                .with_text(TextRef::verbatim(text.clone()))
                .with_accessible_name(TextRef::verbatim(format!("{title} — {text}")))
                .with_state(NodeState::Checked(level == index));
            if index == level {
                chip = chip.with_prominent();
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
        let word = loc.text(format!("ui-mcp-word-{key}"));
        let detail = if count < relevant {
            summary.exceptions.push(word.clone());
            loc.text_with("ui-mcp-partial", &tessera_i18n::fluent_args!["count"=>count.to_string(), "total"=>relevant.to_string()])
        } else {
            let detail_key = if key == "monitors" && level == 1 {
                "places"
            } else {
                key
            };
            loc.text(format!("ui-mcp-{detail_key}-{}", LEVELS[level]))
        };
        summary.by_level[level].push(word);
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
    let result = TreeNode::new(group.child("result"), NodeKind::Note)
        .with_text(TextRef::verbatim(summary.text(&loc, general.mcp_enabled)))
        .with_live(Live::Polite);
    let mut tools = TreeNode::new(group.clone(), NodeKind::Group)
        .with_look(Look::Headed)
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
    let mut subjects = card_at(card, rows).with_look(Look::Boxed);
    subjects.layout.lead = Some(Spacing::Related);
    let mut groups = vec![tools.with_child(subjects)];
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
                .with_child(card_at(card, rows).with_look(Look::Boxed)),
        );
    }
    groups
}

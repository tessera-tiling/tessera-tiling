// SPDX-License-Identifier: Elastic-2.0
//! The current arrangement and recent calls have independent lifetimes.
use super::*;
use tessera_core::mcp::activity::{Action, ActionResult, AgentUndo};
use tessera_ui::preferences::pages::dialogs::{self, window_id};
use tessera_ui::toolkit::component::Tree;

fn group(content: &NodeId) -> NodeId {
    page_id(content).keyed("group", "ui-mcp-activity-title")
}
pub(crate) fn button(content: &NodeId) -> NodeId {
    group(content)
        .child("card")
        .keyed("row", "activity")
        .child("see-all")
}
pub(crate) fn undone(content: &NodeId) -> NodeId {
    group(content)
        .child("card")
        .keyed("row", "undo")
        .child("undone")
}

fn title(action: &Action) -> TextRef {
    tessera_mcp::policy::grants()
        .find(|grant| grant.name == action.permission)
        .map_or_else(
            || subjects::label("ui-mcp-activity-undo-title"),
            |tool| subjects::label(tool.name_text_id),
        )
}
fn detail(loc: &Localizer, a: &Action) -> String {
    format!(
        "{}, {}",
        connect::name(loc, &a.agent),
        connect::ago(loc, a.at)
    )
}
fn row(id: &NodeId) -> TreeNode {
    TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_look(Look::FormRow)
        .with_layout(LayoutSpec {
            compact: Compact::Keep,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
}
pub(super) fn card(content: &NodeId, model: &PreferencesModel) -> Option<TreeNode> {
    let loc = model.localizer();
    let group = group(content);
    let card = group.child("card");
    let actions = &model.general.agent_activity.actions;
    let mut rows = Vec::new();
    let undo = model.general.agent_undo;
    if let AgentUndo::Ready(number) | AgentUndo::Undone(number) = undo {
        let id = card.keyed("row", "undo");
        let copy = if let Some(a) = actions.iter().find(|a| Some(a.number) == number) {
            subjects::copy(
                &id,
                title(a),
                TextRef::verbatim(format!(
                    "{}. {}",
                    loc.text("ui-mcp-activity-undo-title"),
                    if matches!(undo, AgentUndo::Undone(_)) {
                        loc.text("ui-mcp-kept")
                    } else {
                        detail(&loc, a)
                    }
                )),
                None,
            )
        } else {
            let copy = id.child("copy");
            TreeNode::new(copy.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    size: SizeRule::Fill,
                    gap: Some(Spacing::RowDescription),
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(copy.child("title"), NodeKind::Info)
                        .with_text(TextRef::new(pro_ids::UI_MCP_ACTIVITY_UNDO_TITLE)),
                )
        };
        let control = if matches!(undo, AgentUndo::Undone(_)) {
            TreeNode::new(undone(content), NodeKind::Info)
                .with_live(Live::Polite)
                .with_text(subjects::label("ui-mcp-undone"))
        } else {
            TreeNode::new(undo_id(content), NodeKind::Button)
                .with_text(subjects::label("ui-mcp-undo"))
        };
        rows.push(row(&id).with_child(copy).with_child(control));
    }
    if !actions.is_empty() {
        let id = card.keyed("row", "activity");
        let mut counts = Vec::<(&str, usize, usize)>::new();
        for a in actions {
            let refused = usize::from(a.result == ActionResult::Refused);
            if let Some((_, n, r)) = counts
                .iter_mut()
                .find(|(name, _, _)| *name == a.agent.as_str())
            {
                *n += 1;
                *r += refused;
            } else {
                counts.push((&a.agent, 1, refused));
            }
        }
        let summary = counts
            .into_iter()
            .map(|(name, n, r)| {
                let mut text = format!("{}: {n}", connect::name(&loc, name));
                if r > 0 {
                    let refused = loc.text_with(
                        "ui-mcp-refused-count",
                        &tessera_i18n::fluent_args!["count"=>r],
                    );
                    text.push_str(&format!(" ({refused})"));
                }
                text
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let total = loc.text_with(
            "ui-mcp-recent",
            &tessera_i18n::fluent_args!["count"=>actions.len()],
        );
        rows.push(
            row(&id)
                .with_child(subjects::copy(
                    &id,
                    TextRef::verbatim(total),
                    TextRef::verbatim(summary),
                    None,
                ))
                .with_child(
                    TreeNode::new(button(content), NodeKind::Button)
                        .with_text(subjects::label("ui-mcp-see-all")),
                ),
        );
    }
    (!rows.is_empty()).then(|| {
        TreeNode::new(group, NodeKind::Group)
            .with_text(TextRef::new(pro_ids::UI_MCP_ACTIVITY_TITLE))
            .with_heading(HeadingLevel::Two)
            .with_child(card_at(card, rows))
    })
}
pub(crate) fn sheet(model: &PreferencesModel) -> Tree {
    let loc = model.localizer();
    let root = dialogs::sheet_id(&window_id(), "agent-activity");
    let mut list = TreeNode::new(root.child("list"), NodeKind::Group).with_look(Look::Carded);
    for a in &model.general.agent_activity.actions {
        let id = root.child("list").keyed("action", a.number.to_string());
        let result = if model.general.agent_undo == AgentUndo::Undone(Some(a.number)) {
            "ui-mcp-undone"
        } else {
            match a.result {
                ActionResult::Done => "ui-mcp-done",
                ActionResult::NoChange => "ui-mcp-no-change",
                ActionResult::Refused => "ui-mcp-refused",
                ActionResult::Unconfirmed => "ui-mcp-unconfirmed",
            }
        };
        list.children.push(
            row(&id)
                .with_child(subjects::copy(
                    &id,
                    title(a),
                    TextRef::verbatim(detail(&loc, a)),
                    None,
                ))
                .with_child(
                    TreeNode::new(id.child("result"), NodeKind::Info)
                        .with_text(subjects::label(result)),
                ),
        );
    }
    Tree::new(dialogs::sheet(
        &window_id(),
        "agent-activity",
        subjects::label("ui-mcp-history"),
        [
            TreeNode::new(root.child("note"), NodeKind::Note)
                .with_text(subjects::label("ui-mcp-history-note")),
            list,
        ],
    ))
    .expect("unique call numbers")
}

pub(crate) fn deadline(
    model: &PreferencesModel,
    history: bool,
    now: std::time::Instant,
) -> Option<std::time::Instant> {
    let g = &model.general;
    let log = &g.agent_activity;
    let away = log
        .agents
        .iter()
        .filter(|a| !a.connected && g.mcp_listener == McpListenerState::Running)
        .map(|a| a.seen);
    let actions = log
        .actions
        .iter()
        .filter(|a| history || g.agent_undo == AgentUndo::Ready(Some(a.number)))
        .map(|a| a.at);
    away.chain(actions)
        .map(|at| {
            at + std::time::Duration::from_secs(
                (now.saturating_duration_since(at).as_secs() / 60 + 1) * 60,
            )
        })
        .min()
}

#[test]
fn agents_next_visible_minute() {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    let mut m = PreferencesModel::new(&Localizer::with_locale("en"));
    m.general.agent_activity.actions.push(Action {
        agent: String::new(),
        number: 1,
        permission: "list_windows",
        at: now,
        result: ActionResult::Done,
    });
    assert_eq!(deadline(&m, false, now), None);
    assert_eq!(deadline(&m, true, now), Some(now + Duration::from_secs(60)));
    m.general.agent_undo = AgentUndo::Ready(Some(1));
    assert_eq!(
        deadline(&m, false, now + Duration::from_secs(60)),
        Some(now + Duration::from_secs(120))
    );
}

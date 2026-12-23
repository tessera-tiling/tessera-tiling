// SPDX-License-Identifier: GPL-3.0-or-later
//! What the reader sees in a control and what the reader can do to it.

use std::collections::BTreeSet;

use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::component::{NodeKind, NodeState, TreeNode};
use tessera_ui::toolkit::id::NodeId;

/// What the reader sees in the control `node`; `None` for a node that holds no value.
pub(super) fn shown(node: &TreeNode) -> Option<String> {
    match &node.state {
        NodeState::Checked(on) => Some(on.to_string()),
        NodeState::Number(number) => Some(number.value.to_string()),
        NodeState::Text(text) => Some(text.clone()),
        NodeState::None => node.selected.map(|at| node.options[at].key.clone()),
    }
}

/// One thing the reader does.
pub(super) type Step = (NodeId, Edit);

/// What the reader can do to `node` that asks for something else than it shows, with the value
/// it has to show then; `None` when it holds no value to show.
///
/// A long list is walked at its first, middle and last other option.
pub fn inputs(node: &TreeNode) -> Vec<(Edit, Option<String>)> {
    let on = || Some("true".to_owned());
    match (node.kind, &node.state) {
        (NodeKind::Switch, NodeState::Checked(on)) => {
            vec![(Edit::Toggle(!on), Some((!on).to_string()))]
        }
        (NodeKind::Radio, NodeState::Checked(false)) => vec![(Edit::Toggle(true), on())],
        (NodeKind::Radio, _) => Vec::new(),
        (NodeKind::Choice | NodeKind::MenuButton, _) => {
            let others: Vec<usize> = (0..node.options.len())
                .filter(|at| node.selected != Some(*at))
                .collect();
            let picks: BTreeSet<usize> = [0, others.len() / 2, others.len().saturating_sub(1)]
                .into_iter()
                .filter_map(|at| others.get(at).copied())
                .collect();
            let shows = |at: usize| {
                // A list that shows no choice of its own is a menu: it fills other controls.
                node.selected.map(|_| node.options[at].key.clone())
            };
            picks
                .into_iter()
                .map(|at| (Edit::Choice(at), shows(at)))
                .collect()
        }
        // The next value and both ends: a limit the engine does not share shows at an end.
        (_, NodeState::Number(number)) => BTreeSet::from([
            number.value.saturating_add(number.step).min(number.high),
            number.low,
            number.high,
        ])
        .into_iter()
        .filter(|value| *value != number.value)
        .map(|value| (Edit::Number(value), Some(value.to_string())))
        .collect(),
        (NodeKind::Entry | NodeKind::TextField, _) => {
            // Keep a valid draft so its preview and save controls can become enabled.
            let current = shown(node);
            let (first, other) = match current.as_deref() {
                Some(value) if value.parse::<u8>().is_ok() => ("17", "23"),
                Some(value) if value.len() == 5 && value.as_bytes()[2] == b':' => {
                    if node.id.name() == Some("to") {
                        ("21:30", "22:30")
                    } else {
                        ("08:30", "09:30")
                    }
                }
                _ => ("org.example.New", "renamed"),
            };
            let text = if current.as_deref() == Some(first) {
                other
            } else {
                first
            }
            .to_owned();
            vec![(Edit::Text(text.clone()), Some(text))]
        }
        (NodeKind::Color, _) => {
            let color = "#336699".to_owned();
            vec![(Edit::Text(color.clone()), Some(color))]
        }
        // The one of its group that is on already has nothing to do.
        (NodeKind::Chip, NodeState::Checked(true)) => Vec::new(),
        (NodeKind::Chip, NodeState::Checked(false)) => vec![(Edit::Press, on())],
        (
            NodeKind::Button
            | NodeKind::FieldButton
            | NodeKind::Link
            | NodeKind::Chip
            | NodeKind::Fold
            | NodeKind::Card
            | NodeKind::ListRow,
            _,
        ) => vec![(Edit::Press, None)],
        (NodeKind::ShortcutRecorder, _) => {
            let keys = "<Control><Alt><Shift>F9".to_owned();
            vec![
                (Edit::Toggle(true), None),
                (Edit::Text(keys.clone()), Some(keys)),
            ]
        }
        _ => Vec::new(),
    }
}

/// Only non-editable peers may be left out. New kinds need a driver or an explanation.
pub(super) fn skip_reason(node: &TreeNode) -> Option<&'static str> {
    use NodeKind::*;
    Some(match node.kind {
        Radio | Chip if node.state == NodeState::Checked(true) => "already selected",
        Choice | MenuButton if node.options.len() <= 1 => "no alternate selection",
        Number if matches!(&node.state,NodeState::Number(n) if n.low==n.high) => "fixed range",
        Window | Header | Footer | Sidebar | Page | Group | List | Table | Dialog | Question
        | Sheet | SecondarySurface | TrayMenu | SearchPopup => {
            "container, children walked separately"
        }
        Diagram | Preview | Note | Feedback | Info | Banner | Toast | Hud | Notification
        | Separator => "display only",
        AreaBoard => "pointer geometry belongs to the areas provider tests",
        _ => return None,
    })
}
